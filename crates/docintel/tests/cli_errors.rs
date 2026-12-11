//! CLI argument validation.

use std::process::Command;

#[test]
fn nonexistent_path_fails_without_creating_it() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("does-not-exist");
    let out = Command::new(env!("CARGO_BIN_EXE_docintel"))
        .arg(&missing)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("is not a directory"), "stderr: {stderr}");
    assert!(!missing.exists(), "path was created");
}
