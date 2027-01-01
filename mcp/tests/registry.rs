//! Run with rustc before Cargo fetches dependencies. Never log lockfile values.

const ROOT: &str = r#"name = "nmap-metadata""#;
const CRATES_IO: &str = r#"source = "registry+https://github.com/rust-lang/crates.io-index""#;

// Check Cargo's generated format. Cargo itself validates TOML and dependency resolution.
fn public_sources(lock: &str) -> bool {
    // A nonstandard table header must not hide a registry URL outside a package block.
    if lock
        .lines()
        .map(str::trim)
        .any(|line| line.contains("://") && line != CRATES_IO)
    {
        return false;
    }
    let mut roots = 0;
    let mut dependencies = 0;
    for package in lock.split("[[package]]").skip(1) {
        let mut sources = package
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("source"));
        if package.lines().any(|line| line.trim() == ROOT) {
            roots += 1;
            if sources.next().is_some() {
                return false;
            }
        } else {
            dependencies += 1;
            if !sources.eq([CRATES_IO]) {
                return false;
            }
        }
    }
    roots == 1 && dependencies > 0
}

#[test]
fn metadata_dependencies_use_crates_io() {
    let lock = std::fs::read_to_string("Cargo.lock").expect("Cannot read Cargo.lock");
    assert!(
        public_sources(&lock),
        "Expected one local metadata package and only crates.io dependencies in Cargo.lock"
    );
}

#[test]
fn rejects_unknown_missing_or_repeated_sources() {
    let root = format!("[[package]]\n{ROOT}\n");
    let dependency = format!("[[package]]\nname = \"example\"\n{CRATES_IO}\n");
    let valid = format!("{root}{dependency}");
    assert!(public_sources(&valid));
    assert!(public_sources(&valid.replace('\n', "\r\n")));
    assert!(!public_sources(&root));
    assert!(!public_sources(&dependency));
    assert!(!public_sources(&format!("{root}{valid}")));
    assert!(!public_sources(&format!("{valid}{CRATES_IO}")));
    assert!(!public_sources(&format!("{root}{CRATES_IO}\n{dependency}")));
    let extra = "[[ package ]]\nname = \"other\"\nsource = \"registry+https://example.invalid\"";
    assert!(!public_sources(&format!("{extra}\n{valid}")));
    for replacement in [
        "",
        r#"source = "registry+https://example.invalid/index""#,
        r#"source = "git+https://example.invalid/repository""#,
    ] {
        assert!(!public_sources(&valid.replace(CRATES_IO, replacement)));
    }
}
