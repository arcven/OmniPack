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
    bytes: u64,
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
            bytes: 0,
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
        let target = Duration::from_secs_f64((active / duty).max(io));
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
