use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_brookvane-cascade"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn model(input: f64, uncertainty: f64, unit: &str, basis: &str) -> Value {
    json!({
        "schema_version": 1,
        "basis": basis,
        "tolerance": 0,
        "nodes": [{"id": "process"}],
        "flows": [
            {"id": "in", "from": null, "to": "process", "quantity": input,
             "unit": unit, "uncertainty": uncertainty},
            {"id": "out", "from": "process", "to": null, "quantity": 0, "unit": unit}
        ]
    })
}

fn rows(output: &std::process::Output) -> Vec<BTreeMap<String, String>> {
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    let mut lines = text.lines();
    let header: Vec<_> = lines.next().unwrap().split(',').collect();
    assert_eq!(
        header.join(","),
        "scope,id,unit,tolerance,input_nominal,input_lower,input_upper,output_nominal,output_lower,output_upper,residual_nominal,residual_lower,residual_upper,verdict,effective_tolerance,relative_tolerance"
    );
    lines
        .map(|line| {
            let cells: Vec<_> = line.split(',').collect();
            assert_eq!(cells.len(), header.len());
            header
                .iter()
                .zip(cells)
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        })
        .collect()
}

#[test]
fn csv_reports_effective_tolerance_for_process_and_network() {
    let mut m = model(100.0, 0.0, "kg", "mass");
    m["flows"][1]["quantity"] = json!(99);
    m["tolerance"] = json!(0.1);
    m["relative_tolerance"] = json!(0.02);
    let out = run(&["audit", "-", "--format", "csv"], &m.to_string());
    assert_eq!(out.status.code(), Some(0));
    let data = rows(&out);
    assert_eq!(data.len(), 2);
    let json = brookvane_cascade::audit(brookvane_cascade::parse(&m.to_string()).unwrap()).unwrap();
    for (scope, id) in [("node", "process"), ("network", "__network__")] {
        let row = data.iter().find(|r| r["scope"] == scope).unwrap();
        assert_eq!(row["id"], id);
        assert_eq!(row["tolerance"], "0.1");
        assert_eq!(row["residual_nominal"], "1");
        assert_eq!(row["verdict"], "balanced");
        assert_eq!(row["effective_tolerance"], "2.1");
        assert_eq!(row["relative_tolerance"], "0.02");
        let balance = if scope == "node" {
            &json.nodes[0]
        } else {
            &json.network
        };
        assert_eq!(
            Some(row["effective_tolerance"].parse::<f64>().unwrap()),
            balance.effective_tolerance
        );
    }

    let csv = "id,from,to,quantity,unit\nfeed,,process,100,kg\nproduct,process,,99,kg\n";
    let out = run(
        &[
            "audit",
            "-",
            "--input",
            "csv",
            "--basis",
            "mass",
            "--tolerance",
            "0.1",
            "--relative-tolerance",
            "0.02",
            "--format",
            "csv",
        ],
        csv,
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(rows(&out), data);
}

#[test]
fn csv_reports_distinct_process_and_network_tolerances() {
    let m: Value = serde_json::from_str(include_str!("../examples/synthetic.json")).unwrap();
    let mut m = m;
    m["relative_tolerance"] = json!(0.02);
    let out = run(&["audit", "-", "--format", "csv"], &m.to_string());
    assert_eq!(out.status.code(), Some(0));
    let data = rows(&out);
    for (id, expected) in [
        ("sort", "20.1"),
        ("recover", "6.1"),
        ("__network__", "20.1"),
    ] {
        let row = data.iter().find(|r| r["id"] == id).unwrap();
        let actual: f64 = row["effective_tolerance"].parse().unwrap();
        assert!((actual - expected.parse::<f64>().unwrap()).abs() < 1e-12);
    }
}

#[test]
fn csv_without_relative_tolerance_reports_absolute_tolerance() {
    for relative in [None, Some(0.0)] {
        let mut m = model(100.0, 0.0, "kg", "mass");
        m["flows"][1]["quantity"] = json!(100);
        m["tolerance"] = json!(0.1);
        if let Some(r) = relative {
            m["relative_tolerance"] = json!(r);
        }
        let out = run(&["audit", "-", "--format", "csv"], &m.to_string());
        assert_eq!(out.status.code(), Some(0));
        for row in rows(&out) {
            assert!(matches!(row["scope"].as_str(), "node" | "network"));
            assert_eq!(row["effective_tolerance"], "0.1");
            assert_eq!(row["relative_tolerance"], "0");
        }
    }
}

#[test]
fn rejects_quantities_and_uncertainties_lost_during_normalization() {
    let tiny = f64::from_bits(1);
    assert_eq!(tiny, 5e-324);
    for (basis, unit) in [("mass", "g"), ("mass_rate", "g/h"), ("mass_rate", "kg/d")] {
        for (q, u, field) in [
            (tiny, 0.0, "quantity"),
            (1.0, tiny, "uncertainty"),
            (tiny, tiny, "quantity"),
        ] {
            let m = model(q, u, unit, basis);
            for command in ["audit", "validate", "convert"] {
                let out = run(&[command, "-"], &m.to_string());
                assert_eq!(out.status.code(), Some(2), "{command} {unit} {q} {u}");
                assert!(out.stdout.is_empty());
                let error = String::from_utf8(out.stderr).unwrap();
                assert!(error.contains("flow in: underflow"), "{error}");
                assert!(error.contains(field), "{error}");
            }
            let csv = format!(
                "id,from,to,quantity,unit,uncertainty\nin,,process,{q:e},{unit},{u:e}\nout,process,,0,{unit},0\n"
            );
            let out = run(
                &[
                    "audit",
                    "-",
                    "--input",
                    "csv",
                    "--basis",
                    basis,
                    "--tolerance",
                    "0",
                ],
                &csv,
            );
            assert_eq!(out.status.code(), Some(2));
            assert!(String::from_utf8(out.stderr).unwrap().contains("underflow"));
        }
    }
}

#[test]
fn rejects_lost_positive_lower_bound() {
    // The nominal quantity and uncertainty remain nonzero, but the positive
    // lower bound (exactly one subnormal unit) underflows to zero.
    let lower = f64::from_bits(1);
    let uncertainty = f64::from_bits(2000);
    let q = f64::from_bits(2001);
    assert_eq!(q - uncertainty, lower);
    let out = run(
        &["validate", "-"],
        &model(q, uncertainty, "g", "mass").to_string(),
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("lower bound"));
}

#[test]
fn preserves_explicit_zero_and_representable_small_values() {
    let tiny = f64::from_bits(1);
    for (q, u, unit) in [
        (0.0, 0.0, "g"),
        (tiny, 0.0, "kg"),
        (tiny, tiny, "t"),
        (0.000001, 0.000001, "g"),
        (1.0, 1.0, "g"),
    ] {
        let mut m = model(q, u, unit, "mass");
        m["flows"][1]["quantity"] = json!(q);
        let out = run(&["validate", "-"], &m.to_string());
        assert_eq!(out.status.code(), Some(0), "{q:e} {u:e} {unit}");
    }
}

#[test]
fn rejects_nonfinite_normalized_values() {
    for (q, u) in [(f64::MAX, 0.0), (1e306, 0.0), (9e305, 9e305)] {
        let m = model(q, u, "t", "mass");
        for command in ["audit", "validate", "convert"] {
            let out = run(&[command, "-"], &m.to_string());
            assert_eq!(out.status.code(), Some(2));
            assert!(out.stdout.is_empty());
            assert!(String::from_utf8(out.stderr).unwrap().contains("overflow"));
        }
    }
}
