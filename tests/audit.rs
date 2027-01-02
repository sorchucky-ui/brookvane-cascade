use brookvane_cascade::{audit, parse, report_csv, report_text, Verdict};
use serde_json::{json, Value};

fn synthetic() -> Value {
    serde_json::from_str(include_str!("../examples/synthetic.json")).unwrap()
}
fn uncertain() -> Value {
    serde_json::from_str(include_str!("../examples/uncertain.json")).unwrap()
}
fn check(value: &Value) -> Result<brookvane_cascade::Report, String> {
    audit(parse(&value.to_string())?)
}
#[test]
fn synthetic_cascade_balances_all_nodes() {
    let report = check(&synthetic()).unwrap();
    assert_eq!(report.overall, Verdict::Balanced);
    assert_eq!(report.topological_order, ["sort", "recover"]);
    assert_eq!(report.network.input.nominal, 1000.0);
    assert_eq!(report.network.output.nominal, 1000.0);
    assert!(report.nodes.iter().all(|n| n.residual.nominal == 0.0));
    assert_eq!(
        report
            .flows
            .iter()
            .find(|f| f.id == "intermediate")
            .unwrap()
            .canonical
            .nominal,
        300.0
    );
}
#[test]
fn conservative_uncertainty_is_not_a_pass() {
    let report = check(&uncertain()).unwrap();
    assert_eq!(report.overall, Verdict::PossibleBalance);
    assert!((report.network.residual.nominal - 1.5).abs() < 1e-10);
    assert!((report.network.residual.lower + 0.5).abs() < 1e-10);
    assert!((report.network.residual.upper - 3.5).abs() < 1e-10);
}
#[test]
fn unbalanced_local_nodes_cannot_cancel_out_at_network_boundary() {
    let mut m = synthetic();
    m["flows"][2]["quantity"] = json!(290000.0);
    let r = check(&m).unwrap();
    assert_eq!(r.network.verdict, Verdict::Balanced);
    assert_eq!(r.nodes[0].verdict, Verdict::Unbalanced);
    assert_eq!(r.nodes[1].verdict, Verdict::Unbalanced);
    assert_eq!(r.overall, Verdict::Unbalanced);
}
#[test]
fn exact_touching_tolerance_is_possible_not_unbalanced() {
    let mut m = uncertain();
    m["basis"] = json!("mass");
    m["tolerance"] = json!(1);
    m["flows"][0]["unit"] = json!("kg");
    m["flows"][0]["quantity"] = json!(100);
    m["flows"][0]["uncertainty"] = json!(1);
    m["flows"][1]["unit"] = json!("kg");
    m["flows"][1]["quantity"] = json!(98);
    m["flows"][1]["uncertainty"] = json!(0);
    assert_eq!(check(&m).unwrap().overall, Verdict::PossibleBalance);
}
#[test]
fn rejects_missing_endpoints() {
    let mut m = synthetic();
    m["flows"][0].as_object_mut().unwrap().remove("from");
    assert!(check(&m).unwrap_err().contains("missing field"));
}
#[test]
fn rejects_wrong_unit_basis() {
    let mut m = synthetic();
    m["flows"][0]["unit"] = json!("kg/h");
    assert!(check(&m).unwrap_err().contains("unsupported unit"));
}
#[test]
fn rejects_duplicate_node_and_flow_ids() {
    let mut m = synthetic();
    m["nodes"][1]["id"] = json!("sort");
    assert!(check(&m).unwrap_err().contains("duplicate node"));
    let mut m = synthetic();
    m["flows"][1]["id"] = json!("feed");
    assert!(check(&m).unwrap_err().contains("duplicate flow"));
}
#[test]
fn rejects_unknown_nodes() {
    let mut m = synthetic();
    m["flows"][0]["to"] = json!("unknown");
    assert!(check(&m).unwrap_err().contains("unknown target"));
}
#[test]
fn rejects_self_loop_and_cycle() {
    let mut m = synthetic();
    m["flows"][2]["to"] = json!("sort");
    assert!(check(&m).unwrap_err().contains("self-loop"));
    let mut m = synthetic();
    m["flows"].as_array_mut().unwrap().push(json!({
        "id":"loop","from":"recover","to":"sort","quantity":1,"unit":"kg"
    }));
    assert!(check(&m).unwrap_err().contains("cycle"));
}
#[test]
fn rejects_invalid_quantities_and_uncertainty() {
    for (q, u) in [(-1.0, 0.0), (1.0, -0.1), (1.0, 2.0)] {
        let mut m = synthetic();
        m["flows"][0]["quantity"] = json!(q);
        m["flows"][0]["uncertainty"] = json!(u);
        assert!(check(&m).is_err());
    }
}
#[test]
fn rejects_overflow() {
    let mut m = synthetic();
    m["flows"][0]["quantity"] = json!(1e308);
    assert!(check(&m).unwrap_err().contains("overflow"));
}
#[test]
fn rejects_boundary_to_boundary_and_unconnected_nodes() {
    let mut m = synthetic();
    m["flows"][0]["to"] = Value::Null;
    assert!(check(&m).unwrap_err().contains("no process endpoint"));
    let mut m = synthetic();
    m["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"isolated"}));
    assert!(check(&m)
        .unwrap_err()
        .contains("both an input and an output"));
}
#[test]
fn rejects_invalid_ids_and_unknown_json_fields() {
    let mut m = synthetic();
    m["flows"][0]["id"] = json!("=SUM(A1)");
    assert!(check(&m).unwrap_err().contains("invalid flow id"));
    let mut m = synthetic();
    m["flows"][0]["unexpected"] = json!(42);
    assert!(check(&m).unwrap_err().contains("unknown field"));
}
#[test]
fn invalid_schema_and_tolerance_rejected() {
    let mut m = synthetic();
    m["schema_version"] = json!(3);
    assert!(check(&m).unwrap_err().contains("schema_version"));
    let mut m = synthetic();
    m["tolerance"] = json!(-1);
    assert!(check(&m).unwrap_err().contains("tolerance"));
}
#[test]
fn report_stable_after_reordering_nodes_and_flows() {
    let mut m = synthetic();
    let a = serde_json::to_string(&check(&m).unwrap()).unwrap();
    m["nodes"].as_array_mut().unwrap().reverse();
    m["flows"].as_array_mut().unwrap().reverse();
    let b = serde_json::to_string(&check(&m).unwrap()).unwrap();
    assert_eq!(a, b);
}
#[test]
fn text_and_csv_include_all_balances() {
    let report = check(&synthetic()).unwrap();
    assert!(report_text(&report).contains("overall: balanced"));
    let csv = report_csv(&report);
    assert_eq!(csv.lines().count(), 4);
    assert!(csv.contains("network,__network__,kg,"));
    assert!(csv.lines().all(|line| line.split(',').count() == 16));
}
