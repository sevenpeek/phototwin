use image::{ImageBuffer, Rgb};
use std::fs;
use std::process::Command;

#[test]
fn scan_command_generates_report_and_reuses_cache() {
    let temp = tempfile::tempdir().expect("temporary directory");
    let photos = temp.path().join("photos");
    fs::create_dir_all(&photos).expect("create photos");
    let source = ImageBuffer::from_fn(80, 60, |x, y| {
        Rgb([(x * 3) as u8, (y * 4) as u8, ((x + y) * 2) as u8])
    });
    source
        .save(photos.join("original.png"))
        .expect("save original");
    source
        .save(photos.join("resized.png"))
        .expect("save similar image");
    let report = temp.path().join("report.html");
    let cache = temp.path().join("cache.json");

    let first = run(&[
        "scan",
        path(&photos),
        "--report",
        path(&report),
        "--cache",
        path(&cache),
    ]);
    assert!(first.status.success(), "{:?}", first);
    assert!(String::from_utf8_lossy(&first.stdout).contains("Computed 2 new fingerprints"));
    assert!(report.exists());
    assert!(cache.exists());

    let second = run(&[
        "scan",
        path(&photos),
        "--report",
        path(&report),
        "--cache",
        path(&cache),
    ]);
    assert!(second.status.success(), "{:?}", second);
    assert!(String::from_utf8_lossy(&second.stdout).contains("reused 2 cached fingerprints"));
}

fn run(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_phototwin"))
        .args(arguments)
        .output()
        .expect("run PhotoTwin")
}

fn path(path: &std::path::Path) -> &str {
    path.to_str().expect("UTF-8 test path")
}
