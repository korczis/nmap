use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const SERVER: &str = env!("CARGO_BIN_EXE_nmap-metadata");
const CATALOG: &str = include_str!("../../docs/generated/mcp-tools.json");

#[test]
fn checksums_match_the_three_source_files_outside_the_checkout() {
    let output = Command::new(SERVER)
        .arg("--source-checksums")
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut expected = String::new();
    for name in ["nmap.h", "README.md", "configure.ac"] {
        let bytes = std::fs::read(root.join(name)).unwrap();
        expected.push_str(&format!("{:x} *{name}\n", Sha256::digest(bytes)));
    }
    assert_eq!(output.stdout, expected.as_bytes());
    let invalid = Command::new(SERVER)
        .args(["--source-checksums", "other"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
}

#[test]
fn export_is_reproducible_and_extra_flags_are_rejected() {
    let output = Command::new(SERVER).arg("--catalog").output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), CATALOG);
    let invalid = Command::new(SERVER).arg("--other").output().unwrap();
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8(invalid.stderr).unwrap().contains("Usage"));
    let example: Value =
        serde_json::from_str(include_str!("../../examples/clients/mcp.json")).unwrap();
    assert_eq!(
        example,
        json!({"mcpServers": {"nmap-metadata": {
            "command": format!("./mcp/target/release/{}", env!("CARGO_PKG_NAME")),
            "args": []
        }}})
    );
}

#[test]
fn negotiate_list_and_read_every_record_over_stdio() {
    let mut child = Command::new(SERVER)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut id = 0;
    let mut exchange = |method: &str, params: Value| {
        id += 1;
        let mut message = json!({"jsonrpc": "2.0", "method": method, "params": params});
        let notify = method.starts_with("notifications/");
        if !notify {
            message["id"] = json!(id);
        }
        writeln!(stdin, "{message}").unwrap();
        if notify {
            return Value::Null;
        }
        let reply: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        assert_eq!(reply["jsonrpc"], "2.0");
        assert_eq!(reply["id"], id);
        reply
    };

    let hello = exchange(
        "initialize",
        json!({
            "protocolVersion": "2025-11-25",
            "clientInfo": {"name": "metadata-test", "version": "1"},
            "capabilities": {}
        }),
    );
    assert_eq!(hello["result"]["protocolVersion"], "2025-11-25");
    let info = &hello["result"]["serverInfo"];
    assert_eq!(info["name"], "nmap-metadata");
    exchange("notifications/initialized", json!({}));
    assert!(exchange("ping", json!({}))["result"].is_object());
    let listing = exchange("tools/list", json!({}));
    let catalog: Value = serde_json::from_str(CATALOG).unwrap();
    assert_eq!(listing["result"]["tools"], catalog["tools"]);
    let tools = catalog["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 3);
    let mut results = json!({});
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert_eq!(
            tool["inputSchema"],
            json!({
                "type": "object", "properties": {}, "additionalProperties": false
            })
        );
        assert_eq!(
            tool["annotations"],
            json!({
                "readOnlyHint": true, "destructiveHint": false,
                "idempotentHint": true, "openWorldHint": false
            })
        );
        let invalid = exchange(
            "tools/call",
            json!({"name": name, "arguments": {"path":"other"}}),
        );
        assert_eq!(invalid["error"]["code"], -32602);
        let reply = exchange("tools/call", json!({"name":name, "arguments":{}}));
        let result = &reply["result"];
        assert_eq!(result["isError"], false);
        let text = result["content"][0]["text"].as_str().unwrap();
        let data = &result["structuredContent"];
        assert_eq!(serde_json::from_str::<Value>(text).unwrap(), *data);
        assert!(data.is_object());
        results[name] = data.clone();
    }
    assert_eq!(results["nmap_system_version"]["version"], info["version"]);
    assert!(results["nmap_system_version"]["build"].is_u64());
    assert_eq!(
        results["nmap_documentation"]["contributing"],
        "CONTRIBUTING.md"
    );
    assert!(
        results["nmap_build_configuration"]["files"]
            .as_array()
            .unwrap()
            .contains(&json!("Makefile"))
    );
    let invalid = exchange("tools/call", json!({"name":"unknown"}));
    assert_eq!(invalid["error"]["code"], -32602);
    drop(stdin);
    assert!(child.wait().unwrap().success());
}
