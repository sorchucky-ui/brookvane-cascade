use brookvane_cascade::economics::{
    compare_scenarios, format_money_for_language, DisplayLanguage, FxRate, Money, ProductStatus,
    ScenarioInput, StreamValuation,
};
use brookvane_cascade::evidence::DataStatus;
use brookvane_cascade::executive_ui::report_executive_html;
use brookvane_cascade::v2::{DataQualityStatus, PhysicalStatus};
use brookvane_cascade::{audit, parse, report_dot, sanitize_csv_cell};
use serde_json::json;

#[test]
fn b1_assumed_evidence_is_not_confirmed_or_complete() {
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [{"id": "n1", "kind": "process"}],
        "flows": [
            {
                "id": "in1",
                "from": null,
                "to": "n1",
                "quantity": 100.0,
                "unit": "t",
                "evidence": {"source": "estimate", "status": "assumed"}
            },
            {
                "id": "out1",
                "from": "n1",
                "to": null,
                "quantity": 100.0,
                "unit": "t",
                "evidence": {"source": "estimate", "status": "assumed"}
            }
        ]
    });
    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    let v2 = r.v2_audit.as_ref().unwrap();
    assert!((v2.confirmed_mass_share - 0.0).abs() < 1e-9);
    assert!((v2.evidence_coverage.external_input_confirmed_share - 0.0).abs() < 1e-9);
    assert!((v2.evidence_coverage.all_flows_confirmed_share - 0.0).abs() < 1e-9);
    assert!((v2.evidence_coverage.documented_flows_share - 1.0).abs() < 1e-9);
    assert_eq!(v2.axes.data_quality, DataQualityStatus::Partial);
    assert_eq!(v2.evidence_coverage.unverified_flow_ids.len(), 2);

    // When all flows are measured/contract and no unknown components exist -> Complete.
    let mut confirmed = model.clone();
    confirmed["flows"][0]["evidence"]["status"] = json!("measured");
    confirmed["flows"][1]["evidence"]["status"] = json!("contract");
    let r2 = audit(parse(&confirmed.to_string()).unwrap()).unwrap();
    let v2_ok = r2.v2_audit.as_ref().unwrap();
    assert!((v2_ok.confirmed_mass_share - 1.0).abs() < 1e-9);
    assert_eq!(v2_ok.axes.data_quality, DataQualityStatus::Complete);
    assert!(v2_ok.evidence_coverage.unverified_flow_ids.is_empty());
}

#[test]
fn b2_compare_scenarios_rejects_negative_costs_sold_without_price_and_nan() {
    let base_stream = || StreamValuation {
        flow_id: "p1".into(),
        status: ProductStatus::Sold,
        payable_tonnes: 100.0,
        unit_price: Some(Money::from_units(1000)),
        impurity_discount_per_t: None,
        logistics_per_t: None,
        preparation_per_t: None,
    };
    let base_scenario = |streams: Vec<StreamValuation>| ScenarioInput {
        id: "A".into(),
        name: "Base".into(),
        currency: "RUB".into(),
        fx_date: None,
        period: "annual".into(),
        boundary_id: "site".into(),
        streams,
        matrix_tonnes: 500.0,
        matrix_price_per_t: None,
        opex: Some(Money::from_units(1000)),
        verified_disposal_savings: None,
    };

    // Negative impurity_discount_per_t
    let mut s = base_stream();
    s.impurity_discount_per_t = Some(Money::from_units(-500));
    assert!(compare_scenarios(&[base_scenario(vec![s])]).is_err());

    // Negative logistics_per_t
    let mut s = base_stream();
    s.logistics_per_t = Some(Money::from_units(-200));
    assert!(compare_scenarios(&[base_scenario(vec![s])]).is_err());

    // Negative opex
    let mut sc = base_scenario(vec![base_stream()]);
    sc.opex = Some(Money::from_units(-1));
    assert!(compare_scenarios(&[sc]).is_err());

    // Sold stream without unit_price
    let mut s = base_stream();
    s.unit_price = None;
    assert!(compare_scenarios(&[base_scenario(vec![s])]).is_err());

    // matrix_tonnes = NaN or infinity or negative (even when matrix_price_per_t is None)
    for bad in [f64::NAN, f64::INFINITY, -10.0] {
        let mut sc = base_scenario(vec![base_stream()]);
        sc.matrix_tonnes = bad;
        assert!(compare_scenarios(&[sc]).is_err());
    }
}

#[test]
fn m1_dry_basis_with_100_percent_moisture_rejected_even_at_zero_quantity() {
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [{"id": "n1", "kind": "process"}],
        "flows": [
            {
                "id": "dry_zero",
                "from": null,
                "to": "n1",
                "quantity": 0.0,
                "unit": "t",
                "mass_basis": "dry",
                "moisture": {"fraction": 1.0, "basis": "wet_mass"}
            }
        ]
    });
    assert!(audit(parse(&model.to_string()).unwrap()).is_err());
}

#[test]
fn m3_and_l5_html_ui_mass_rate_unit_and_localization() {
    let model = json!({
        "schema_version": 2,
        "basis": "mass_rate",
        "tolerance": 0.1,
        "nodes": [{"id": "n1", "kind": "process"}],
        "flows": [
            {"id": "f_in", "from": null, "to": "n1", "quantity": 5000.0, "unit": "kg/h"},
            {"id": "f_out", "from": "n1", "to": null, "quantity": 5000.0, "unit": "kg/h"}
        ]
    });
    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    let html = report_executive_html(&r).unwrap();
    assert!(html.contains(r#"report.canonical_unit === "kg/h" ? " t/h" : " t""#));
    assert!(html.contains(r#"fxDisplay: "显示金额""#));
    assert!(html.contains(r#"fxDate: "汇率日期""#));
    assert!(html.contains(r#"rubMln: "M RUB""#));
}

#[test]
fn m4_fx_date_validation_and_decimals_clamp() {
    let bad_date = FxRate {
        currency: "USD".into(),
        nominal: 1,
        value_rub: 83.0028,
        date: "not-a-date".into(),
        source: "CBR".into(),
        sha256: None,
        status: Some(DataStatus::Measured),
        evidence_id: None,
    };
    assert!(bad_date.rub_per_unit().is_err());

    let good = FxRate {
        date: "2026-12-31".into(),
        ..bad_date
    };
    assert!(good.rub_per_unit().is_ok());

    let dm = format_money_for_language(Money::from_units(8300), DisplayLanguage::En, &[good], 400);
    assert!(!dm.display.contains("NaN"));
    assert!(!dm.display.contains("inf"));
}

#[test]
fn m5_node_stocks_accounted_in_elemental_balance() {
    // 1) With stock.components: opening 100 t (10% Fe) + feed 100 t (10% Fe) = output 150 t (10% Fe) + closing 50 t (10% Fe) -> Pass!
    let balanced_stock = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [{
            "id": "yard",
            "kind": "stockpile",
            "stock": {
                "opening": 100.0,
                "closing": 50.0,
                "unit": "t",
                "components": [{"element": "Fe", "fraction": 0.1, "unit": "mass_fraction"}]
            }
        }],
        "flows": [
            {
                "id": "in1",
                "from": null,
                "to": "yard",
                "quantity": 100.0,
                "unit": "t",
                "components": [{"element": "Fe", "fraction": 0.1, "unit": "mass_fraction"}]
            },
            {
                "id": "out1",
                "from": "yard",
                "to": null,
                "quantity": 150.0,
                "unit": "t",
                "components": [{"element": "Fe", "fraction": 0.1, "unit": "mass_fraction"}]
            }
        ]
    });
    let r = audit(parse(&balanced_stock.to_string()).unwrap()).unwrap();
    let fe = &r.v2_audit.as_ref().unwrap().elemental_balances[0];
    assert_eq!(fe.element, "Fe");
    assert_eq!(fe.status, PhysicalStatus::Pass);

    // 2) Without stock.components and non-zero stock change -> Incomplete (not false Fail).
    let mut no_comp = balanced_stock.clone();
    no_comp["nodes"][0]["stock"]
        .as_object_mut()
        .unwrap()
        .remove("components");
    let r2 = audit(parse(&no_comp.to_string()).unwrap()).unwrap();
    let fe2 = &r2.v2_audit.as_ref().unwrap().elemental_balances[0];
    assert_eq!(fe2.status, PhysicalStatus::Incomplete);
}

#[test]
fn l1_csv_formula_with_leading_whitespace_is_escaped() {
    assert_eq!(sanitize_csv_cell(" =1+1"), "' =1+1");
    assert_eq!(sanitize_csv_cell("  +SUM(A1:A2)"), "'  +SUM(A1:A2)");
    assert_eq!(sanitize_csv_cell(" -10"), "' -10");
    assert_eq!(sanitize_csv_cell(" @cmd"), "' @cmd");
    assert_eq!(sanitize_csv_cell("normal text"), "normal text");
}

#[test]
fn l2_html_report_escapes_html_comments_and_script_tags() {
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [{"id": "n1", "kind": "process"}],
        "flows": [
            {
                "id": "f1",
                "from": null,
                "to": "n1",
                "quantity": 10.0,
                "unit": "t",
                "evidence": {"source": "<!-- </script><script>alert(1)</script> -->"}
            },
            {"id": "f2", "from": "n1", "to": null, "quantity": 10.0, "unit": "t"}
        ]
    });
    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    let html = report_executive_html(&r).unwrap();
    assert!(!html.contains("<!-- </script>"));
    assert!(html.contains(r"\u003c!-- \u003c/script>"));
}

#[test]
fn l3_v2_dot_uses_provena_cascade_graph_name() {
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "nodes": [{"id": "n1", "kind": "process"}],
        "flows": [
            {"id": "f1", "from": null, "to": "n1", "quantity": 10.0, "unit": "t"},
            {"id": "f2", "from": "n1", "to": null, "quantity": 10.0, "unit": "t"}
        ]
    });
    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    assert!(report_dot(&r).starts_with("digraph provena_cascade {"));
}

#[test]
fn l7_money_format_millions_exact_i128_rounding() {
    // 1.005 million RUB = 1_005_000_000_000 micro-units -> half-away-from-zero to 2dp = "1.01"
    let m = Money {
        micro: 1_005_000_000_000,
    };
    assert_eq!(m.format_millions(2), "1.01");
    // Negative half-away-from-zero
    let neg = Money {
        micro: -1_005_000_000_000,
    };
    assert_eq!(neg.format_millions(2), "-1.01");
    // Large value beyond f64 2^53 precision (~10 trillion RUB)
    let huge = Money {
        micro: 10_000_000_000_010_000_000,
    };
    assert_eq!(huge.format_millions(6), "10000000.000010");
}
