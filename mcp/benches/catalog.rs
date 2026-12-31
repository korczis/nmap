//! Measure cold process startup, source parsing, schema derivation and JSON export together.
use std::process::Command;
use std::time::Instant;

fn main() {
    let count = 20;
    let start = Instant::now();
    for _ in 0..count {
        let output = Command::new(env!("CARGO_BIN_EXE_nmap-metadata"))
            .arg("--catalog")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            output.stdout,
            include_bytes!("../../docs/generated/mcp-tools.json")
        );
    }
    println!(
        "Mean catalog export over {count} launches = {:?}",
        start.elapsed() / count
    );
}
