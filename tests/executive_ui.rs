use brookvane_cascade::{audit, parse, report_executive_html};
use std::process::Command;

#[test]
fn executive_html_is_offline_self_contained_and_contains_report_data() {
    let model = parse(include_str!("../examples/synthetic-red-mud.json")).unwrap();
    let rep = audit(model).unwrap();
    let html = report_executive_html(&rep).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("Provena Cascade"));
    assert!(html.contains("by Brookvane"));
    assert!(html.contains("brookvane.ru"));
    assert!(html.contains("cascade-report-data"));
    assert!(html.contains("hatch-residual"));
    assert!(html.contains("Ctrl+K"));
    assert!(html.contains("magnetic_sep"));
    assert!(!html.contains("<script src=\"http"));
    assert!(!html.contains("<link rel=\"stylesheet\" href=\"http"));
    assert!(!html.contains("@import url("));
}

#[test]
fn cli_supports_executive_html_format_and_preserves_exit_codes() {
    let out = Command::new(env!("CARGO_BIN_EXE_brookvane-cascade"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "audit",
            "examples/synthetic-red-mud.json",
            "--format",
            "executive-html",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let html = String::from_utf8(out.stdout).unwrap();
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("fe_concentrate"));
}
