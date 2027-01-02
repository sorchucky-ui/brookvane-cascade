use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: Option<&str>) -> std::process::Output {
    let mut p = Command::new(env!("CARGO_BIN_EXE_brookvane-cascade"));
    p.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if input.is_some() {
        p.stdin(Stdio::piped());
    }
    let mut child = p.spawn().unwrap();
    if let Some(data) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(data.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}
#[test]
fn command_json_balanced() {
    let out = run(
        &["audit", "examples/synthetic.json", "--format", "json"],
        None,
    );
    assert_eq!(out.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["overall"], "balanced");
    assert_eq!(json["canonical_unit"], "kg");
    assert_eq!(json["network"]["residual"]["nominal"].as_f64(), Some(0.0));
}
#[test]
fn command_csv_uncertain() {
    let out = run(
        &["audit", "examples/uncertain.json", "--format", "csv"],
        None,
    );
    assert_eq!(out.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out.stdout).contains("possible_balance"));
}
#[test]
fn command_stdin_unbalanced() {
    let mut m: Value = serde_json::from_str(include_str!("../examples/synthetic.json")).unwrap();
    m["flows"][4]["quantity"] = 40.into();
    let out = run(&["audit", "-"], Some(&m.to_string()));
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("overall: unbalanced"));
}
#[test]
fn command_invalid_json_and_format() {
    let out = run(&["audit", "-"], Some("{oops"));
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("invalid JSON"));
    let out = run(
        &["audit", "examples/synthetic.json", "--format", "xml"],
        None,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("format must be"));
}
#[test]
fn command_help() {
    let out = run(&["--help"], None);
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("Usage:"));
}
