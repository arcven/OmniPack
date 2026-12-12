#![cfg(windows)]
use omnipack_core::{
    archive::{self, Codec},
    catalog, jobs, paths,
};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};
fn fixture() -> tempfile::TempDir {
    let root = std::env::var_os("OMNIPACK_TEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    tempfile::tempdir_in(root).unwrap()
}
#[test]
fn codec_matrix_restores_exact_content() {
    let dir = fixture();
    let root = dir.path();
    let stop = AtomicBool::new(false);
    let mut seed = 317u32;
    let noise = (0..65539)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect();
    for (k, data) in [
        Vec::new(),
        vec![255],
        (0..=255).collect(),
        vec![97; 2 * 1024 * 1024 + 1],
        noise,
    ]
    .into_iter()
    .enumerate()
    {
        let src = root.join(format!("δ-資料-{k}.dat"));
        fs::write(&src, &data).unwrap();
        for codec in archive::CODECS {
            let out = root.join(format!("{k}-{codec:?}.omni"));
            let restored = root.join(format!("{k}-{codec:?}.bin"));
            let proof =
                archive::pack(root, &src, &out, codec, None, &stop, &mut |_, _| {}).unwrap();
            assert_eq!(proof.original_sha256, proof.restored_sha256);
            let second = archive::recover(&out, Some(&restored), &stop, &mut |_, _| {}).unwrap();
            assert_eq!(proof.original_sha256, second.restored_sha256);
            assert_eq!(fs::read(&restored).unwrap(), data);
            assert!(archive::recover(&out, Some(&restored), &stop, &mut |_, _| {}).is_err());
            assert!(archive::pack(root, &src, &out, codec, None, &stop, &mut |_, _| {}).is_err());
        }
        assert_eq!(fs::read(src).unwrap(), data);
    }
}
#[test]
fn bad_input_or_cancellation_never_commits_output() {
    let dir = fixture();
    let root = dir.path();
    let src = root.join("input.dat");
    let arc = root.join("sample.omni");
    let dst = root.join("new.dat");
    fs::write(&src, b"repeat repeat repeat").unwrap();
    let run = AtomicBool::new(false);
    let stop = AtomicBool::new(true);
    assert!(archive::pack(root, &src, &arc, Codec::Zstd, None, &stop, &mut |_, _| {}).is_err());
    assert!(!arc.exists());
    archive::pack(root, &src, &arc, Codec::Zstd, None, &run, &mut |_, _| {}).unwrap();
    assert!(archive::recover(&arc, Some(&dst), &stop, &mut |_, _| {}).is_err());
    let raw = fs::read(&arc).unwrap();
    for damaged in [
        Vec::new(),
        raw[..48].to_vec(),
        {
            let mut a = raw.clone();
            a[8] = 255;
            a
        },
        {
            let mut a = raw.clone();
            a[16..24].fill(255);
            a
        },
        {
            let mut a = raw.clone();
            a[32] ^= 1;
            a
        },
        {
            let mut a = raw.clone();
            *a.last_mut().unwrap() ^= 1;
            a
        },
        {
            let mut a = raw.clone();
            a.push(0);
            a
        },
    ] {
        fs::write(&arc, damaged).unwrap();
        assert!(archive::recover(&arc, Some(&dst), &run, &mut |_, _| {}).is_err());
        assert!(!dst.exists());
    }
    assert!(paths::absolute(&root.join("..").join("elsewhere")).is_err());
}
#[test]
fn plan_roundtrip_scope_staleness_and_batch_proof() {
    let tmp = fixture();
    let scope = tmp.path().join("source");
    let destination = tmp.path().join("outputs");
    fs::create_dir(&scope).unwrap();
    fs::create_dir(&destination).unwrap();
    let data = b"structured fixture row 2026-01-01\n".repeat(10000);
    let p = scope.join("first.csv");
    fs::write(&p, &data).unwrap();
    fs::write(scope.join("second.csv"), b"distinct record\n".repeat(10000)).unwrap();
    fs::write(scope.join("copy-a.txt"), b"identical data").unwrap();
    fs::write(scope.join("copy-b.txt"), b"identical data").unwrap();
    fs::write(scope.join("do-not-read.pem"), &data).unwrap();
    let stop = AtomicBool::new(false);
    let snap = catalog::scan(std::slice::from_ref(&scope), &stop, &mut |_, _| {}).unwrap();
    assert_eq!(snap.entries.len(), 4);
    assert_eq!(snap.skipped_protected, 1);
    let db_path = tmp.path().join("scan.omnicatalog");
    omnipack_core::catalog_db::save(&snap, &db_path, &stop).unwrap();
    let db =
        rusqlite::Connection::open_with_flags(&db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM file_entry", [], |r| r
            .get::<_, u32>(0))
            .unwrap(),
        4
    );
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        2
    );
    assert!(omnipack_core::catalog_db::save(&snap, &db_path, &stop).is_err());
    let dup = catalog::duplicates(&snap, &stop, &mut |_, _| {}).unwrap();
    assert_eq!(dup.groups.len(), 1);
    assert_eq!(dup.groups[0].paths.len(), 2);
    let plan = catalog::plan(&snap, &stop, &mut |_, _| {}).unwrap();
    assert_eq!(plan.candidates.len(), 2);
    assert_eq!(plan.duplicate_review.groups.len(), 1);
    let id = jobs::plan_id(&plan).unwrap();
    let file = tmp.path().join("plan.json");
    jobs::save_json(&file, &plan).unwrap();
    let again = jobs::load_plan(&file).unwrap();
    assert_eq!(jobs::plan_id(&again).unwrap(), id);
    assert!(jobs::execute(
        &plan,
        "wrong",
        &plan.roots,
        &destination,
        &stop,
        &mut |_, _| {}
    )
    .is_err());
    assert!(jobs::execute(
        &plan,
        &id,
        &[tmp.path().to_path_buf()],
        &destination,
        &stop,
        &mut |_, _| {}
    )
    .is_err());
    fs::write(&p, b"changed").unwrap();
    let batch = jobs::execute(
        &again,
        &id,
        &again.roots,
        &destination,
        &stop,
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(
        (batch.verified, batch.failed, batch.actual_reclaimed_bytes),
        (1, 1, 0)
    );
    assert!(batch.directory.join("journal.jsonl").is_file());
    assert_eq!(fs::read(&p).unwrap(), b"changed");
    assert!(jobs::execute(
        &again,
        &id,
        &again.roots,
        &destination,
        &stop,
        &mut |_, _| {}
    )
    .is_err());
}

#[test]
fn cleanup_review_checks_age_and_extension_without_removing_files() {
    use std::time::{Duration, SystemTime};
    let temp = fixture();
    for name in [
        "old.tmp",
        "old.temp",
        "fresh.tmp",
        "old.txt",
        "old.part",
        "old.crdownload",
    ] {
        let path = temp.path().join(name);
        fs::write(&path, b"synthetic contents").unwrap();
        if name.starts_with("old") {
            fs::OpenOptions::new()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(31 * 86400))
                .unwrap();
        }
    }
    let scan = catalog::scan(&[temp.path().to_owned()], &false.into(), &mut |_, _| {}).unwrap();
    let reviews: Vec<_> = scan.entries.iter().filter(|e| e.cleanup_review).collect();
    assert_eq!(reviews.len(), 2);
    assert!(reviews.iter().any(|e| e.path.ends_with("old.tmp")));
    assert!(reviews.iter().any(|e| e.path.ends_with("old.temp")));
    assert!(reviews.iter().all(|e| !e.eligible));
    assert!(!reviews[0].eligible);
    assert_eq!(fs::read(&reviews[0].path).unwrap(), b"synthetic contents");
}
