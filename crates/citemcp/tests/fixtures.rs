//! End-to-end test harness. Fixtures live in `tests/fixtures/` at the workspace root.

use std::path::PathBuf;

pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

#[test]
fn fixtures_dir_exists() {
    assert!(fixtures_dir().is_dir(), "missing {:?}", fixtures_dir());
}
