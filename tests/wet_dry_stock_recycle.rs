use brookvane_cascade::{audit, parse, v2::PhysicalStatus, Verdict};
use serde_json::json;

#[test]
fn wet_dry_control_number_100t_20pct_moisture_1pct_dry_fe() {
    // Spec v6 §5.3 & §5.4 control number:
    // 100 t wet, 20% moisture => 80 t dry, 20 t water; 1% dry Fe => 0.8 t Fe (800 kg).
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [{"id": "dryer", "kind": "process"}],
        "flows": [
            {
                "id": "wet_feed",
                "from": null,
                "to": "dryer",
                "quantity": 100.0,
                "unit": "t",
                "mass_basis": "wet",
                "moisture": {"fraction": 0.20, "basis": "wet_mass"},
                "components": [
                    {"element": "Fe", "fraction": 0.01, "unit": "mass_fraction", "basis": "dry", "status": "known"}
                ]
            },
            {
                "id": "dry_product",
                "from": "dryer",
                "to": null,
                "quantity": 80.0,
                "unit": "t",
                "mass_basis": "dry",
                "moisture": {"fraction": 0.0, "basis": "wet_mass"},
                "components": [
                    {"element": "Fe", "fraction": 0.01, "unit": "mass_fraction", "basis": "dry", "status": "known"}
                ]
            },
            {
                "id": "evaporated_water",
                "from": "dryer",
                "to": null,
                "quantity": 20.0,
                "unit": "t",
                "mass_basis": "wet",
                "moisture": {"fraction": 1.0, "basis": "wet_mass"},
                "components": [
                    {"element": "Fe", "fraction": 0.0, "unit": "mass_fraction", "basis": "wet", "status": "known"}
                ]
            }
        ]
    });

    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    assert_eq!(r.overall, Verdict::Balanced);
    let v2a = r.v2_audit.as_ref().unwrap();
    assert_eq!(v2a.axes.physical_consistency, PhysicalStatus::Pass);

    let feed_bd = v2a
        .flow_mass_breakdown
        .iter()
        .find(|b| b.flow_id == "wet_feed")
        .unwrap();
    assert!((feed_bd.wet_mass.unwrap().nominal - 100_000.0).abs() < 1e-6);
    assert!((feed_bd.dry_mass.unwrap().nominal - 80_000.0).abs() < 1e-6);
    assert!((feed_bd.water_mass.unwrap().nominal - 20_000.0).abs() < 1e-6);

    let fe = v2a
        .elemental_balances
        .iter()
        .find(|e| e.element == "Fe")
        .unwrap();
    assert_eq!(fe.status, PhysicalStatus::Pass);
    assert!((fe.network.input.nominal - 800.0).abs() < 1e-6);
    assert!((fe.network.output.nominal - 800.0).abs() < 1e-6);
}

#[test]
fn red_mud_600kt_dry_at_22pct_moisture_gives_769230_77t_wet() {
    // Spec v6 §5.4 control number: 600 000 t dry at 22% moisture => 769 230.77 t wet.
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 1.0,
        "nodes": [{"id": "plant", "kind": "process"}],
        "flows": [
            {
                "id": "rm_feed",
                "from": null,
                "to": "plant",
                "quantity": 600000.0,
                "unit": "t",
                "mass_basis": "dry",
                "moisture": {"fraction": 0.22, "basis": "wet_mass"}
            },
            {
                "id": "rm_out",
                "from": "plant",
                "to": null,
                "quantity": 600000.0,
                "unit": "t",
                "mass_basis": "dry",
                "moisture": {"fraction": 0.22, "basis": "wet_mass"}
            }
        ]
    });

    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    let v2a = r.v2_audit.as_ref().unwrap();
    let bd = v2a
        .flow_mass_breakdown
        .iter()
        .find(|b| b.flow_id == "rm_feed")
        .unwrap();
    let wet_tonnes = bd.wet_mass.unwrap().nominal / 1000.0;
    assert!(
        (wet_tonnes - 769_230.7692307692).abs() < 1e-4,
        "got {wet_tonnes}"
    );
}

#[test]
fn unknown_moisture_makes_dry_basis_component_incomplete_not_zero() {
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [{"id": "p", "kind": "process"}],
        "flows": [
            {
                "id": "in_wet_unknown_m",
                "from": null,
                "to": "p",
                "quantity": 100.0,
                "unit": "t",
                "mass_basis": "wet",
                "moisture": {"fraction": null, "basis": "wet_mass"},
                "components": [
                    {"element": "Fe", "fraction": 0.01, "unit": "mass_fraction", "basis": "dry", "status": "known"}
                ]
            },
            {
                "id": "out",
                "from": "p",
                "to": null,
                "quantity": 100.0,
                "unit": "t",
                "mass_basis": "wet",
                "moisture": {"fraction": 0.20, "basis": "wet_mass"},
                "components": [
                    {"element": "Fe", "fraction": 0.01, "unit": "mass_fraction", "basis": "dry", "status": "known"}
                ]
            }
        ]
    });

    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    let v2a = r.v2_audit.as_ref().unwrap();
    assert_eq!(v2a.axes.physical_consistency, PhysicalStatus::Incomplete);
    assert_eq!(v2a.elemental_balances[0].status, PhysicalStatus::Incomplete);
}

#[test]
fn stock_control_number_20_plus_100_minus_110_minus_10_equals_zero() {
    // Spec v6 §5.3 & §5.4 control number: opening 20 + in 100 - out 110 - closing 10 = 0.
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [
            {
                "id": "warehouse",
                "kind": "stockpile",
                "stock": {"opening": 20.0, "closing": 10.0, "unit": "t"}
            }
        ],
        "flows": [
            {"id": "supply", "from": null, "to": "warehouse", "quantity": 100.0, "unit": "t"},
            {"id": "dispatch", "from": "warehouse", "to": null, "quantity": 110.0, "unit": "t"}
        ]
    });

    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    assert_eq!(r.overall, Verdict::Balanced);
    assert!((r.nodes[0].residual.nominal).abs() < 1e-9);
    assert!((r.network.residual.nominal).abs() < 1e-9);

    let ss = r.v2_audit.as_ref().unwrap().stock_summary.as_ref().unwrap();
    assert!((ss.opening_total.nominal - 20_000.0).abs() < 1e-6);
    assert!((ss.closing_total.nominal - 10_000.0).abs() < 1e-6);
    assert!((ss.net_change.nominal - (-10_000.0)).abs() < 1e-6);
}

#[test]
fn explicit_recycle_3x_internal_turnover_does_not_inflate_external_sales() {
    // Spec v6 §5.3 control number: 3x internal recirculation must not inflate external output.
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [
            {"id": "reactor", "kind": "process"},
            {"id": "separator", "kind": "process"}
        ],
        "flows": [
            {"id": "fresh_feed", "from": null, "to": "reactor", "quantity": 100.0, "unit": "t"},
            {"id": "reactor_out", "from": "reactor", "to": "separator", "quantity": 400.0, "unit": "t"},
            {"id": "recycle_loop", "from": "separator", "to": "reactor", "quantity": 300.0, "unit": "t", "class": "internal", "recycle": true},
            {"id": "final_product", "from": "separator", "to": null, "quantity": 100.0, "unit": "t", "class": "product"}
        ]
    });

    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    assert_eq!(r.overall, Verdict::Balanced);
    assert!((r.network.input.nominal - 100_000.0).abs() < 1e-6);
    assert!((r.network.output.nominal - 100_000.0).abs() < 1e-6);

    let rs = r
        .v2_audit
        .as_ref()
        .unwrap()
        .recycle_summary
        .as_ref()
        .unwrap();
    assert_eq!(rs.recycle_flow_ids, vec!["recycle_loop"]);
    assert!((rs.internal_recycle_total.nominal - 300_000.0).abs() < 1e-6);
    assert!((rs.external_output_total.nominal - 100_000.0).abs() < 1e-6);
    assert!((rs.internal_turnover_ratio.unwrap() - 3.0).abs() < 1e-9);

    // Without explicit recycle: true, the same cycle MUST still be rejected!
    let mut unmarked = model;
    unmarked["flows"][2]
        .as_object_mut()
        .unwrap()
        .remove("recycle");
    let err = audit(parse(&unmarked.to_string()).unwrap()).unwrap_err();
    assert!(err.contains("cycle detected"), "got: {err}");
}
