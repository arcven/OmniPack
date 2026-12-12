//! Isolate an approved archive batch from the desktop and its WebView.
use crate::{
    catalog::Plan,
    control::{self, Profile},
    jobs, Progress,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

const ARG: &str = "--omnipack-batch-worker";
const MAX_INPUT: u64 = 66 << 20;

pub fn dispatch() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(ARG)) {
        return false;
    }
    let reply = match execute() {
        Ok(batch) => json!({"result":batch}),
        Err(e) => json!({"error":format!("{e:#}")}),
    };
    let _ = writeln!(io::stdout().lock(), "{reply}");
    true
}

fn execute() -> Result<Value> {
    let mut input = BufReader::new(io::stdin());
    let mut line = Vec::new();
    (&mut input).take(MAX_INPUT).read_until(b'\n', &mut line)?;
    ensure!(line.last() == Some(&b'\n'), "Missing or oversized plan");
    let (plan, id, roots, out, resume, profile): (
        Plan,
        String,
        Vec<PathBuf>,
        PathBuf,
        bool,
        Profile,
    ) = serde_json::from_slice(&line)?;
    drop(line);
    let stop = Arc::new(AtomicBool::new(false));
    let pause = Arc::new(AtomicBool::new(false));
    let (halt, waiting) = (stop.clone(), pause.clone());
    std::thread::spawn(move || {
        let mut cmd = [0u8];
        while input.read_exact(&mut cmd).is_ok() {
            match cmd[0] {
                b'P' => waiting.store(true, Ordering::Release),
                b'R' => waiting.store(false, Ordering::Release),
                _ => break,
            }
        }
        halt.store(true, Ordering::Release);
    });
    let mut last = Instant::now();
    let mut tick = |stage: &str, n: u64| {
        if last.elapsed() >= Duration::from_millis(130) || stage.starts_with("Batch ") {
            if writeln!(io::stdout().lock(), "{}", json!({"stage":stage,"count":n})).is_err() {
                stop.store(true, Ordering::Release);
            }
            last = Instant::now();
        }
    };
    let batch = control::run(profile, pause, || {
        jobs::execute_reviewed(&plan, &id, &roots, &out, &stop, &mut tick, resume)
    })?;
    Ok(serde_json::to_value(batch)?)
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

pub fn apply(
    plan: &Plan,
    id: &str,
    roots: &[PathBuf],
    out: &Path,
    resume: bool,
    profile: Profile,
    stop: &AtomicBool,
    pause: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Value> {
    ensure!(!stop.load(Ordering::Acquire), "Operation cancelled");
    let mut command = Command::new(std::env::current_exe()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = Process(
        command
            .arg(ARG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?,
    );
    let (block, rate, duty) = profile.limits();
    let cpu = if duty < 1. {
        (duty * 10000.).round() as u32
    } else {
        0
    };
    let limit = profile.memory_ceiling().unwrap_or(0) as usize;
    #[cfg(windows)]
    let _job = omnipack_platform::bound_worker(&child.0, limit, cpu)
        .context("Windows could not enforce the worker profile. No archive work started")?;
    let mut input = child.0.stdin.take().context("Worker input unavailable")?;
    let mut output = BufReader::new(child.0.stdout.take().context("Worker output unavailable")?);
    let message = serde_json::to_vec(&(plan, id, roots, out, resume, profile))?;
    ensure!(
        message.len() < MAX_INPUT as usize,
        "Batch exceeds the worker input budget"
    );
    input.write_all(&message)?;
    input.write_all(b"\n")?;
    drop(message);
    let done = AtomicBool::new(false);
    let mut result = std::thread::scope(|scope| {
        let finished = &done;
        scope.spawn(move || {
            let mut paused = false;
            while !finished.load(Ordering::Acquire) {
                if stop.load(Ordering::Acquire) {
                    let _ = input.write_all(b"C");
                    break;
                }
                let next = pause.load(Ordering::Acquire);
                if paused != next {
                    if input.write_all(if next { b"P" } else { b"R" }).is_err() {
                        break;
                    }
                    paused = next;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let response = (|| -> Result<Value> {
            loop {
                let mut line = String::new();
                let n = (&mut output).take(1024 * 1024).read_line(&mut line)?;
                ensure!(
                    n > 0 && line.ends_with('\n'),
                    "Batch worker interrupted. Check available memory and resume the verified job."
                );
                let mut msg: Value = serde_json::from_str(&line)?;
                if let Some(error) = msg["error"].as_str() {
                    anyhow::bail!("{error}")
                }
                if msg["result"].is_object() {
                    return Ok(msg["result"].take());
                }
                if let Some(stage) = msg["stage"].as_str() {
                    progress(stage, msg["count"].as_u64().unwrap_or(0));
                }
            }
        })();
        done.store(true, Ordering::Release);
        response
    })?;
    ensure!(
        child.0.wait()?.success(),
        "Worker exited before final acknowledgement"
    );
    result["worker_limits"] = json!({"windows_job_verified":cfg!(windows),"processes":1,
        "process_commit_bytes":profile.memory_ceiling(),"cpu_rate_per_10000":if cpu==0{None}else{Some(cpu)},
        "transfer_bytes_per_second":if rate==0{None}else{Some(rate)},"buffer_bytes":block});
    Ok(result)
}
