use brookvane_cascade::{audit, parse, parse_csv, Basis, Verdict};
use serde_json::{json, Value};
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brookvane-cascade"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .unwrap()
}
fn synthetic() -> Value {
    serde_json::from_str(include_str!("../examples/synthetic.json")).unwrap()
}
const JSON: &str = include_str!("../examples/synthetic.json");
const CSV: &str = include_str!("../examples/synthetic.csv");

#[test]
fn csv_import_matches_json_and_accepts_spreadsheet_delimiters() {
    let expected = serde_json::to_value(audit(parse(JSON).unwrap()).unwrap()).unwrap();
    for input in [
        CSV.to_string(),
        CSV.replace(',', ";"),
        CSV.replace(',', "\t"),
        format!("\u{feff}{}", CSV.replace('\n', "\r\n")),
        CSV.lines()
            .map(|l| {
                l.split(',')
                    .map(|c| format!("\"{c}\""))
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect::<Vec<_>>()
            .join("\n"),
    ] {
        let model = parse_csv(&input, Basis::Mass, 0.1).unwrap();
        let actual = serde_json::to_value(audit(model).unwrap()).unwrap();
        assert_eq!(actual, expected);
    }
}

#[test]
fn malformed_csv_is_rejected() {
    for input in [
        "",
        "id,from,to,quantity\n",
        "id,from,to,quantity,unit,unit\n",
        "id,from,to,quantity,unit,extra\n",
        "id,from,to,quantity,unit\na,,p,1\n",
        "id,from,to,quantity,unit\na,,p,abc,kg\n",
        "id,from,to,quantity,unit\n\"a,,p,1,kg\n",
        "id,from,to,quantity,unit\n\"a\"x,,p,1,kg\n",
        "id,from,to,quantity,unit\n\na,,p,1,kg\n",
    ] {
        assert!(parse_csv(input, Basis::Mass, 0.1).is_err(), "{input:?}");
    }
    let negative = "id,from,to,quantity,unit\na,,p,-1,kg\nb,p,,1,kg\n";
    assert!(audit(parse_csv(negative, Basis::Mass, 0.1).unwrap()).is_err());
}

#[test]
fn json_requires_objects_and_accepts_bom() {
    let m = synthetic();
    let root = json!([1, "mass", 0.1, m["nodes"], m["flows"]]);
    assert!(parse(&root.to_string()).is_err());
    let mut node = synthetic();
    node["nodes"][0] = json!(["sort"]);
    assert!(parse(&node.to_string()).unwrap_err().contains("nodes[0]"));
    let mut flow = synthetic();
    flow["flows"][0] = json!(["feed", null, "sort", 1, "t"]);
    assert!(parse(&flow.to_string()).unwrap_err().contains("flows[0]"));
    assert!(parse(&format!("\u{feff}{JSON}")).is_ok());
    let duplicate = JSON.replacen(
        "\"tolerance\": 0.1",
        "\"tolerance\": 0.1, \"tolerance\": 0.2",
        1,
    );
    assert_ne!(duplicate, JSON);
    assert!(parse(&duplicate).unwrap_err().contains("duplicate field"));
}

#[test]
fn relative_tolerance_scales_each_balance() {
    let mut m = synthetic();
    m["flows"][4]["quantity"] = json!(49);
    let r = audit(parse(&m.to_string()).unwrap()).unwrap();
    assert_eq!(r.overall, Verdict::Unbalanced);
    let original = serde_json::to_value(&r).unwrap();
    assert!(original.get("relative_tolerance").is_none());
    assert!(original["nodes"][0].get("effective_tolerance").is_none());

    m["relative_tolerance"] = json!(0.005);
    let r = audit(parse(&m.to_string()).unwrap()).unwrap();
    assert_eq!(r.overall, Verdict::Balanced);
    assert_eq!(r.nodes[0].effective_tolerance, Some(5.1));
    assert_eq!(r.nodes[1].effective_tolerance, Some(1.6));

    for bad in [json!(-0.1), Value::Null, json!("0.1")] {
        m["relative_tolerance"] = bad;
        assert!(parse(&m.to_string()).and_then(audit).is_err());
    }
}

#[test]
fn cycle_error_names_affected_processes() {
    let mut m = synthetic();
    m["flows"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"back","from":"recover","to":"sort","quantity":1,"unit":"kg"}));
    let e = audit(parse(&m.to_string()).unwrap()).unwrap_err();
    assert!(e.contains("cycle detected"));
    assert!(e.contains("recover, sort"));
}

#[test]
fn graph_and_flow_exports_preserve_streams_and_exit_codes() {
    for format in ["dot", "mermaid", "flows-csv"] {
        let out = run(&["audit", "examples/synthetic.json", "--format", format]);
        assert_eq!(out.status.code(), Some(0));
        let text = String::from_utf8(out.stdout).unwrap();
        for id in ["feed", "product_a", "intermediate", "product_b", "residual"] {
            assert!(text.contains(id), "{format}: {id}");
        }
        let out = run(&[
            "audit",
            &format!("--format={format}"),
            "examples/uncertain.json",
        ]);
        assert_eq!(out.status.code(), Some(3));
    }
    let mut m = synthetic();
    m["flows"][4]["quantity"] = json!(40);
    let converted = run(&["convert", "examples/synthetic.json"]);
    assert_eq!(converted.status.code(), Some(0));
    let report = audit(parse(&m.to_string()).unwrap()).unwrap();
    let dot = brookvane_cascade::report_dot(&report);
    assert!(dot.contains("unbalanced"));
    assert!(dot.contains("#f8d7da"));
}

#[test]
fn cli_csv_conversion_validation_and_version() {
    let csv = [
        "convert",
        "examples/synthetic.csv",
        "--input",
        "csv",
        "--basis",
        "mass",
        "--tolerance",
        "0.1",
    ];
    let out = run(&csv);
    assert_eq!(out.status.code(), Some(0));
    let model = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
    assert_eq!(audit(model).unwrap().overall, Verdict::Balanced);

    assert_eq!(
        run(&["audit", "examples/synthetic.csv", "--input", "csv"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        run(&["validate", "examples/uncertain.json"]).status.code(),
        Some(0)
    );
    assert_eq!(run(&["validate", "missing.json"]).status.code(), Some(2));
    assert_eq!(
        run(&[
            "audit",
            "examples/synthetic.json",
            "--format=json",
            "--format=csv"
        ])
        .status
        .code(),
        Some(2)
    );
    let version = run(&["--version"]);
    assert_eq!(
        String::from_utf8(version.stdout).unwrap().trim(),
        format!("brookvane-cascade {}", env!("CARGO_PKG_VERSION"))
    );
    let schema = run(&["schema"]);
    let schema: Value = serde_json::from_slice(&schema.stdout).unwrap();
    assert_eq!(schema["properties"]["relative_tolerance"]["type"], "number");
}

#[test]
fn output_file_never_overwrites_existing_data() {
    let path = std::env::temp_dir().join(format!(
        "brookvane-cascade-test-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let p = path.to_str().unwrap();
    let first = run(&[
        "audit",
        "examples/uncertain.json",
        "--format",
        "json",
        "--output",
        p,
    ]);
    assert_eq!(first.status.code(), Some(3));
    assert!(first.stdout.is_empty());
    let saved = std::fs::read_to_string(&path).unwrap();
    let second = run(&["audit", "examples/synthetic.json", "--output", p]);
    assert_eq!(second.status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), saved);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn readable_text_does_not_change_machine_readable_precision() {
    let out = run(&["audit", "examples/uncertain.json"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("separate: in=100 out=98.5 residual=1.5 bounds=[-0.5,3.5]"));
    let out = run(&["audit", "examples/uncertain.json", "--format", "json"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let original = audit(parse(include_str!("../examples/uncertain.json")).unwrap()).unwrap();
    assert_eq!(
        v["network"]["input"]["nominal"].as_f64().unwrap(),
        original.network.input.nominal
    );
}
