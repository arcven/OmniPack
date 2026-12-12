#![cfg(windows)]
use omnipack_core::catalog;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};
#[test]
#[ignore = "creates and removes 50,101 disposable Windows files"]
fn multi_root_disk_catalog() {
    let parent = std::env::var_os("OMNIPACK_TEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let sandbox = tempfile::tempdir_in(parent).unwrap();
    let a = sandbox.path().join("a");
    let b = sandbox.path().join("b-猫");
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    for i in 0..50_100 {
        let root = if i < 50_050 { &a } else { &b };
        fs::File::create(root.join(format!("{i}.txt"))).unwrap();
    }
    let note = b.join("données.txt");
    fs::write(&note, vec![7; 8000]).unwrap();
    fs::hard_link(&note, b.join("linked.txt")).unwrap();
    let protected = b.join(".ssh");
    fs::create_dir(&protected).unwrap();
    fs::write(protected.join("example.txt"), "exclude").unwrap();
    let denied = b.join("denied");
    fs::create_dir(&denied).unwrap();
    // Apply and remove a deny ACE only on a fresh, empty directory inside this fixture.
    let acl = |args: &[&str]| {
        Command::new("icacls.exe")
            .arg(&denied)
            .args(args)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(acl(&["/deny", "*S-1-1-0:(RD)"]));
    let roots = [a, b];
    let stop = AtomicBool::new(false);
    let scan = catalog::indexed_scan(&roots, &stop, &mut |_, _| {}, 0);
    assert!(acl(&["/remove:d", "*S-1-1-0"]));
    let scan = scan.unwrap();
    assert_eq!(scan.files, 50_101);
    assert!(scan.entries.is_empty());
    assert_eq!(scan.coverage[0].files, 50_050);
    assert_eq!(scan.coverage[1].files, 51);
    assert_eq!(scan.skipped_links, 1);
    assert_eq!(scan.skipped_protected, 1);
    assert!(scan.inaccessible >= 1);
    assert!(scan.coverage[1].state.contains("Partial"));
    let disk = scan.index.as_ref().unwrap();
    let (count, last) = disk.page(50_000, 200, "", false).unwrap();
    assert_eq!(count, 50_101);
    assert_eq!(last.len(), 101);
    let top = disk.folders(None, 0).unwrap();
    assert_eq!(top.allocated, scan.allocated_bytes);
    assert_eq!(top.logical, 8000);
    assert_eq!(top.children.len(), 2);
    assert_eq!(
        top.children.iter().map(|f| f.allocated).sum::<u64>(),
        top.allocated
    );
    let detail = disk.folders(roots[1].to_str(), 0).unwrap();
    assert_eq!(detail.direct_files, 51);
    assert_eq!(detail.direct_allocated, scan.allocated_bytes);
    let partial = catalog::indexed_scan(
        &roots,
        &stop,
        &mut |_, n| {
            if n == 25 {
                stop.store(true, Ordering::Relaxed);
            }
        },
        0,
    )
    .unwrap();
    assert_eq!(partial.files, 25);
    assert_eq!(partial.coverage[0].state, "Cancelled");
    assert_eq!(partial.coverage[1].state, "Not started after cancellation");
    println!("Windows catalog: {} files, {} and {} per root, {} bytes allocated, {} access errors, {} hard link. Cancellation preserved 25 entries.",scan.files,scan.coverage[0].files,scan.coverage[1].files,scan.allocated_bytes,scan.inaccessible,scan.skipped_links);
}
