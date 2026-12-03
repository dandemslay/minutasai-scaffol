//! Integration smoke test: verifies the crate package metadata is wired up.
//! Also gives `cargo` a real `test` target so build-script link args marked
//! `cargo:rustc-link-arg-tests` are valid (see build.rs).
#[test]
fn package_version_is_set() {
    assert!(!env!("CARGO_PKG_VERSION").is_empty());
}
