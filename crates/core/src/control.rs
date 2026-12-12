use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Quiet,
    #[default]
    Balanced,
    Maximum,
}
impl Profile {
    pub fn memory_ceiling(self) -> Option<u64> {
        match self {
            Self::Quiet => Some(384 << 20),
            Self::Balanced => Some(768 << 20),
            Self::Maximum => None,
        }
    }
    /// Transfer buffer bytes, total streaming throughput per second, and maximum active worker fraction.
    pub fn limits(self) -> (usize, u64, f64) {
        match self {
            Self::Quiet => (32 * 1024, 8 << 20, 0.35),
            Self::Balanced => (64 * 1024, 64 << 20, 0.75),
            Self::Maximum => (128 * 1024, 0, 1.),
        }
    }
}
struct Budget {
    profile: Profile,
    paused: Arc<AtomicBool>,
    since: Instant,
    admitted_until: Instant,
    bytes: u64,
    usage: Option<omnipack_platform::WorkerUsage>,
}
thread_local! {static BUDGET:RefCell<Option<Budget>>=const{RefCell::new(None)};}
pub fn run<T>(profile: Profile, paused: Arc<AtomicBool>, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Budget>);
    impl Drop for Restore {
        fn drop(&mut self) {
            BUDGET.with(|b| b.replace(self.0.take()));
        }
    }
    let _scope = Restore(BUDGET.with(|b| {
        b.replace(Some(Budget {
            profile,
            paused,
            since: Instant::now(),
            admitted_until: Instant::now(),
            bytes: 0,
            usage: omnipack_platform::worker_usage(),
        }))
    }));
    f()
}
pub fn active_profile() -> Profile {
    BUDGET.with(|b| b.borrow().as_ref().map_or(Profile::Maximum, |b| b.profile))
}
pub fn block() -> usize {
    BUDGET.with(|b| {
        b.borrow()
            .as_ref()
            .map_or(128 * 1024, |b| b.profile.limits().0)
    })
}
/// Admit one bounded logical block before forwarding it. Unused idle time
/// cannot build up transfer credits. OS metadata and other processes are separate.
pub fn admit(bytes: u64, stop: &AtomicBool) -> anyhow::Result<()> {
    let due = BUDGET.with(|slot| {
        let mut budget = slot.borrow_mut();
        let b = budget.as_mut()?;
        let (_, rate, _) = b.profile.limits();
        if rate == 0 {
            return None;
        }
        let duration = Duration::from_secs_f64(bytes as f64 / rate as f64);
        let now = Instant::now();
        // Permit at most one block of scheduler jitter, never idle accumulation.
        if now.saturating_duration_since(b.admitted_until) > duration {
            b.admitted_until = now;
        }
        b.admitted_until += duration;
        Some(b.admitted_until)
    });
    if let Some(due) = due {
        while let Some(left) = due.checked_duration_since(Instant::now()) {
            anyhow::ensure!(!stop.load(Ordering::Acquire), "Operation cancelled");
            thread::sleep(left.min(Duration::from_millis(15)));
        }
    }
    anyhow::ensure!(!stop.load(Ordering::Acquire), "Operation cancelled");
    Ok(())
}
pub fn account(bytes: u64) {
    BUDGET.with(|b| {
        if let Some(b) = b.borrow_mut().as_mut() {
            b.bytes += bytes;
        }
    })
}
pub fn wait(stop: &AtomicBool) {
    BUDGET.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(b) = slot.as_mut() else {
            return;
        };
        if b.paused.load(Ordering::Acquire) {
            while b.paused.load(Ordering::Acquire) && !stop.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(30));
            }
            b.usage = omnipack_platform::worker_usage();
            b.since = Instant::now();
            b.bytes = 0;
        }
        let (_, rate, duty) = b.profile.limits();
        let active = b.since.elapsed().as_secs_f64();
        let io = if rate == 0 {
            0.
        } else {
            b.bytes as f64 / rate as f64
        };
        if active < 0.04 && io < 0.04 {
            return;
        }
        let mut delay = if b.usage.is_some() {
            io
        } else {
            (active / duty).max(io)
        };
        let current = omnipack_platform::worker_usage();
        if let (Some(prev), Some(now)) = (b.usage, current) {
            let cpu = now.cpu_100ns.saturating_sub(prev.cpu_100ns) as f64 / 10_000_000.;
            delay = delay.max(cpu / duty);
            if rate > 0 {
                delay = delay.max(now.io_bytes.saturating_sub(prev.io_bytes) as f64 / rate as f64)
            }
        }
        b.usage = current;
        let target = Duration::from_secs_f64(delay);
        while b.since.elapsed() < target && !stop.load(Ordering::Relaxed) {
            thread::sleep(
                target
                    .saturating_sub(b.since.elapsed())
                    .min(Duration::from_millis(20)),
            );
        }
        b.since = Instant::now();
        b.bytes = 0;
    })
}

pub fn memory_check() -> anyhow::Result<()> {
    BUDGET.with(|slot|{
        if let Some(b)=slot.borrow().as_ref(){
            if let (Some(limit),Some(sample))=(b.profile.memory_ceiling(),b.usage){
                anyhow::ensure!(sample.private_bytes<=limit,"Process memory exceeded this worker profile. Close other work or select a larger profile.");
            }
        }
        Ok(())
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_ceiling_stops_a_worker_at_its_checkpoint() {
        run(Profile::Quiet, Arc::new(AtomicBool::new(false)), || {
            BUDGET.with(|s| {
                s.borrow_mut().as_mut().unwrap().usage = Some(omnipack_platform::WorkerUsage {
                    private_bytes: 385 << 20,
                    ..Default::default()
                })
            });
            assert!(memory_check().is_err());
        });
        assert!(memory_check().is_ok());
        #[cfg(windows)]
        assert!(omnipack_platform::worker_usage().unwrap().private_bytes > 0);
    }
}
