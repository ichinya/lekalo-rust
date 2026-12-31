use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn invoke(operation: &str, input: Value) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lekalo-rust-check"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let wire = json!({
        "protocol": "lekalo/runtime/v1", "request_id": "test-request",
        "operation": operation, "input": input
    });
    stdin
        .write_all(&serde_json::to_vec(&wire).unwrap())
        .unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

fn request(operation: &str, input: Value) -> Value {
    let output = invoke(operation, input);
    assert!(output.status.success());
    let response: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["protocol"], "lekalo/runtime/v1");
    assert_eq!(response["request_id"], "test-request");
    response["result"].clone()
}

#[test]
fn advertises_the_package_syntax_capabilities() {
    let info = request("describe", json!({}));
    let package: Value =
        serde_json::from_str(include_str!("../../../lekalo.package.json")).unwrap();
    assert_eq!(info["version"], package["version"]);
    assert_eq!(package["command"], json!([env!("CARGO_PKG_NAME")]));
    let mut keys: Vec<&str> = info
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "binding_apis",
            "capabilities",
            "id",
            "operations",
            "rules_api",
            "version"
        ]
    );
    assert_eq!(info["id"], "lekalo-rust");
    assert_eq!(
        info["capabilities"],
        json!(["source.declarations/v1", "source.matches/v1"])
    );
    assert_eq!(info["operations"], json!(["check", "target.version"]));
    assert_eq!(info["rules_api"], json!(["lekalo/contract-rules/v1"]));
    assert_eq!(info["binding_apis"], json!(["lekalo-rust.queries/v1"]));
}

#[test]
fn evaluates_target_version_for_editions_and_toolchain_bounds() {
    for version in [
        "2018", "2021", "2024", "1.70", "1.70.0", "1.89.0", "1.99", "1.99.5",
    ] {
        assert_eq!(
            request("target.version", json!({ "version": version })),
            json!({ "version": version, "supported": true }),
            "{version}"
        );
    }
    for version in [
        "2015", "2027", "2024.0", "1.69", "1.69.9", "1.100", "2.0", "1", "1.089", "nightly",
    ] {
        assert_eq!(
            request("target.version", json!({ "version": version })),
            json!({ "version": version, "supported": false }),
            "{version}"
        );
    }
    for bad_input in [
        json!({}),
        json!({ "version": "" }),
        json!({ "version": 2021 }),
        json!({ "version": "2024", "extra": true }),
    ] {
        let output = invoke("target.version", bad_input);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn uses_the_shared_declaration_fixture() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../test/portable-contract.json")).unwrap();
    let run = |content: &Value| {
        request(
            "check",
            json!({
                "files": [{"path": fixture["path"], "content": content}],
                "rules": [{"id": "fixture", "rules": fixture["rules"]}]
            }),
        )
    };
    assert_eq!(
        run(&fixture["valid"]),
        json!({"state":"complete","facts":{"fixture":{"public-declaration":{"declarations":[
            {"path":"lib.rs","kind":"function","name":"health"}
        ]}}}})
    );
    assert_eq!(
        run(&fixture["invalid"])["facts"]["fixture"]["public-declaration"]["declarations"],
        json!([])
    );
}

#[test]
fn captures_from_selected_rust_files_and_reports_incomplete_evidence() {
    let query = r#"((struct_item name: (type_identifier) @boundary) (#eq? @boundary "Response"))"#;
    let run = |content: &str, query: &str| {
        request(
            "check",
            json!({
                "files": [
                    {"path": "notes.md", "content": "ignored"},
                    {"path": "mod.rs", "content": content}
                ],
                "rules": [{"id":"wire","rules":{
                    "requires": ["source.matches/v1"],
                    "bindings": {"lekalo-rust.queries/v1": {"response": query}},
                    "checks": [{"id":"response"}]
                }}]
            }),
        )
    };
    assert_eq!(
        run("struct Response {} struct Other {}", query),
        json!({"state":"complete","facts":{"wire":{"response":{"matches":[
            {"path":"mod.rs","kind":"boundary","name":"Response"}
        ]}}}})
    );
    let partial = json!({"state":"partial","facts":{}});
    assert_eq!(run("struct Response {", query), partial);
    assert_eq!(run("struct Response {}", "(not_a_rust_node)"), partial);
}
