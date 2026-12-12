#![cfg(windows)]
use omnipack_core::{
    archive::{self, Codec},
    catalog,
    control::{self, Profile},
    history, jobs,
};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
fn sandbox() -> tempfile::TempDir {
    tempfile::tempdir_in(
        std::env::var_os("OMNIPACK_TEST_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
    )
    .unwrap()
}
#[test]
fn cancellation_during_encoding_and_verification_leaves_no_output() {
    let tmp = sandbox();
    let src = tmp.path().join("notes.txt");
    let dest = tmp.path().join("out.omni");
    let data = vec![83; 2 << 20];
    fs::write(&src, &data).unwrap();
    for target in ["Compressing", "Verifying payload"] {
        let stop = AtomicBool::new(false);
        assert!(archive::pack(
            tmp.path(),
            &src,
            &dest,
            Codec::Zstd,
            None,
            &stop,
            &mut |s, _| {
                if s == target {
                    stop.store(true, Ordering::Release);
                }
            }
        )
        .is_err());
        assert!(stop.load(Ordering::Acquire));
        assert!(!dest.exists());
        assert_eq!(fs::read(&src).unwrap(), data);
    }
}
#[test]
fn pause_resumes_and_cancel_interrupts_pause() {
    for cancelled in [true, false] {
        let paused = Arc::new(AtomicBool::new(true));
        let stop = Arc::new(AtomicBool::new(false));
        let p = paused.clone();
        let s = stop.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            control::run(Profile::Quiet, p, || {
                tx.send(()).unwrap();
                omnipack_core::checkpoint(&s)
            })
        });
        rx.recv().unwrap();
        std::thread::sleep(Duration::from_millis(70));
        assert!(!worker.is_finished());
        if cancelled {
            stop.store(true, Ordering::Release);
        } else {
            paused.store(false, Ordering::Release);
        }
        assert_eq!(worker.join().unwrap().is_err(), cancelled);
    }
}
#[test]
fn profiles_bound_the_transfer_buffer_and_quiet_throughput() {
    let stop = AtomicBool::new(false);
    for (p, n) in [
        (Profile::Quiet, 32768),
        (Profile::Balanced, 65536),
        (Profile::Maximum, 131072),
    ] {
        control::run(p, Arc::new(AtomicBool::new(false)), || {
            assert_eq!(control::block(), n);
            let t = Instant::now();
            control::account(1 << 20);
            omnipack_core::checkpoint(&stop).unwrap();
            if matches!(p, Profile::Quiet) {
                assert!(t.elapsed() >= Duration::from_millis(118));
            }
        })
    }
}
#[test]
fn interrupted_batch_reloads_committed_files_without_creating_duplicates() {
    let temp = sandbox();
    let input = temp.path().join("files");
    let out = temp.path().join("archives");
    fs::create_dir(&input).unwrap();
    fs::create_dir(&out).unwrap();
    for i in 1..=3 {
        fs::write(input.join(format!("{i}.txt")), vec![i as u8; 8192 * i]).unwrap();
    }
    let stop = AtomicBool::new(false);
    let scan = catalog::indexed_scan(&[input], &stop, &mut |_, _| {}, 0).unwrap();
    let plan = catalog::plan(&scan, &stop, &mut |_, _| {}).unwrap();
    let id = jobs::plan_id(&plan).unwrap();
    let first = jobs::execute(&plan, &id, &plan.roots, &out, &stop, &mut |stage, n| {
        if stage.starts_with("Batch ") && n == 1 {
            stop.store(true, Ordering::Release);
        }
    })
    .unwrap();
    assert!(first.cancelled);
    assert_eq!(first.verified, 1);
    let restored = jobs::load_plan(&first.directory.join("approved-plan.json")).unwrap();
    stop.store(false, Ordering::Release);
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .open(first.directory.join("journal.jsonl"))
        .unwrap()
        .write_all(b"{partial")
        .unwrap();
    let resumed = jobs::execute_reviewed(
        &restored,
        &id,
        &restored.roots,
        &out,
        &stop,
        &mut |_, _| {},
        true,
    )
    .unwrap();
    assert_eq!(
        (resumed.verified, resumed.reused, resumed.failed),
        (3, 1, 0)
    );
    let ledger = temp.path().join("history.sqlite3");
    let n = history::begin(
        &ledger,
        "archive batch",
        &serde_json::json!({"directory":first.directory}),
    )
    .unwrap();
    assert_eq!(
        history::page(&ledger, 0).unwrap()["entries"][0]["state"],
        "started"
    );
    history::finish(&ledger, n, "completed", &serde_json::json!({"verified":3})).unwrap();
    assert_eq!(
        history::page(&ledger, 0).unwrap()["entries"][0]["details"]["verified"],
        3
    );
}

#[test]
fn restart_across_roots_keeps_finished_rows_and_rechecks_the_interrupted_root() {
    let tmp = sandbox();
    let roots = [tmp.path().join("one"), tmp.path().join("two")];
    for root in &roots {
        fs::create_dir(root).unwrap();
        fs::write(root.join("first.txt"), "before").unwrap();
    }
    let db = tmp.path().join("scan-resume.sqlite3");
    let stop = AtomicBool::new(false);
    let first = catalog::resumable_scan(
        &roots,
        &stop,
        &mut |s, n| {
            if s == "Files indexed" && n == 2 {
                stop.store(true, Ordering::Relaxed)
            }
        },
        &db,
        false,
    )
    .unwrap();
    assert!(first.truncated);
    drop(first);
    stop.store(false, Ordering::Relaxed);
    assert!(catalog::resumable_scan(&roots[..1], &stop, &mut |_, _| {}, &db, true).is_err());
    fs::write(roots[1].join("extra.txt"), "after").unwrap();
    let next = catalog::resumable_scan(&roots, &stop, &mut |_, _| {}, &db, true).unwrap();
    assert_eq!(next.files, 3);
    assert!(next.coverage[0].state.starts_with("Saved"));
    assert_eq!(next.coverage[1].files, 2);
    assert_eq!(next.index.unwrap().folders(None, 0).unwrap().logical, 17);
    assert!(catalog::resumable_scan(&roots, &stop, &mut |_, _| {}, &db, true).is_err());
}

#[test]
fn rejects_a_different_valid_archive_when_restoring_from_vault() {
    let dir = sandbox();
    let source = dir.path().join("model.txt");
    let archive = dir.path().join("backup.omni");
    let dest = dir.path().join("restored.txt");
    let stop = AtomicBool::new(false);
    fs::write(&source, "different file").unwrap();
    omnipack_core::archive::pack(
        dir.path(),
        &source,
        &archive,
        omnipack_core::archive::Codec::Zstd,
        None,
        &stop,
        &mut |_, _| {},
    )
    .unwrap();
    assert!(omnipack_core::archive::recover_checked(
        &archive,
        Some(&dest),
        Some(&"0".repeat(64)),
        &stop,
        &mut |_, _| {}
    )
    .is_err());
    assert!(!dest.exists());
}
