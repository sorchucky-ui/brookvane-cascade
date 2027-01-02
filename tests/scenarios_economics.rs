use brookvane_cascade::economics::{
    capex_to_ebitda_ratio, compare_scenarios, reagent_breakeven_price_per_t, Money, ProductStatus,
    ScenarioInput, StreamValuation,
};
use brookvane_cascade::{report_economics_csv, sanitize_csv_cell};

fn red_mud_scenarios(
    matrix_price_rub_per_t: f64,
    opex: Option<(i64, i64, i64)>,
) -> Vec<ScenarioInput> {
    let mp = Money::from_f64(matrix_price_rub_per_t).unwrap();
    // Exact Spec v6 §5.3 & §5.4 control numbers:
    // Scenario A: Fe concentrate revenue 799.12 mln RUB, matrix = 472 882 t
    // Scenario B: non-matrix revenue 876.05 mln RUB (+76.93 mln), matrix = 409 523 t (delta 63 359 t)
    // Scenario C: non-matrix revenue 880.76 mln RUB (+4.71 mln), matrix = 372 882 t (delta 36 641 t)
    let make = |id: &str, name: &str, rev_rub: i64, matrix_t: f64, op: Option<i64>| ScenarioInput {
        id: id.into(),
        name: name.into(),
        currency: "RUB".into(),
        period: "2027-annual".into(),
        boundary_id: "plant-gate".into(),
        fx_date: Some("2027-01-02".into()),
        streams: vec![StreamValuation {
            flow_id: format!("{id}_non_matrix"),
            status: ProductStatus::Sold,
            payable_tonnes: 1.0,
            unit_price: Some(Money::from_units(rev_rub)),
            impurity_discount_per_t: None,
            logistics_per_t: None,
            preparation_per_t: None,
        }],
        matrix_tonnes: matrix_t,
        matrix_price_per_t: Some(mp),
        opex: op.map(Money::from_units),
        verified_disposal_savings: None,
    };
    vec![
        make(
            "A",
            "Base pre-feasibility",
            799_120_000,
            472_882.0,
            opex.map(|o| o.0),
        ),
        make(
            "B",
            "Separate Sc option",
            876_050_000,
            409_523.0,
            opex.map(|o| o.1),
        ),
        make(
            "C",
            "R&D deep processing",
            880_760_000,
            372_882.0,
            opex.map(|o| o.2),
        ),
    ]
}

#[test]
fn red_mud_control_numbers_at_425_2_and_4252_rub_per_t() {
    // At N = 425.2 RUB/t:
    // B - A = +49.989753 mln RUB (+49.99), C - B = -10.869753 mln RUB (-10.87).
    let cmp1 = compare_scenarios(&red_mud_scenarios(425.2, None)).unwrap();
    assert_eq!(cmp1.deltas.len(), 2);
    assert!((cmp1.deltas[0].displaced_matrix_tonnes - 63_359.0).abs() < 1e-9);
    assert!((cmp1.deltas[1].displaced_matrix_tonnes - 36_641.0).abs() < 1e-9);
    assert_eq!(cmp1.deltas[0].delta_total_revenue_mln_6dp, "49.989753");
    assert_eq!(cmp1.deltas[0].delta_total_revenue_mln_2dp, "49.99");
    assert_eq!(cmp1.deltas[1].delta_total_revenue_mln_6dp, "-10.869753");
    assert_eq!(cmp1.deltas[1].delta_total_revenue_mln_2dp, "-10.87");

    // Unknown OPEX => contribution MUST be None (never 0!).
    assert!(cmp1.deltas[0].delta_contribution.is_none());
    assert!(cmp1.scenarios[0].contribution.is_none());

    // Breakeven displaced matrix price (before OPEX):
    // B vs A = 1214.19 RUB/t; C vs B = 128.54 RUB/t.
    let be_b = cmp1.deltas[0].breakeven_matrix_price_per_t.unwrap();
    let be_c = cmp1.deltas[1].breakeven_matrix_price_per_t.unwrap();
    assert!((be_b - 1214.192143).abs() < 0.01, "got {be_b}");
    assert!((be_c - 128.544527).abs() < 0.01, "got {be_c}");

    // At N = 4252 RUB/t:
    // B - A = -192.472468 mln RUB (-192.47), C - B = -151.087532 mln RUB (-151.09).
    let cmp2 = compare_scenarios(&red_mud_scenarios(4252.0, None)).unwrap();
    assert_eq!(cmp2.deltas[0].delta_total_revenue_mln_6dp, "-192.472468");
    assert_eq!(cmp2.deltas[0].delta_total_revenue_mln_2dp, "-192.47");
    assert_eq!(cmp2.deltas[1].delta_total_revenue_mln_6dp, "-151.087532");
    assert_eq!(cmp2.deltas[1].delta_total_revenue_mln_2dp, "-151.09");
}

#[test]
fn acid_breakeven_and_zsho_capex_ebitda_guard() {
    // Sulfuric acid breakeven price: ~4497 RUB/t at 76.93 mln RUB / 17 107.38 t.
    let be_acid = reagent_breakeven_price_per_t(Money::from_units(76_930_000), 17_107.38).unwrap();
    assert!((be_acid - 4496.89).abs() < 0.1, "got {be_acid}");

    // ZSHO CAPEX 4 000 / EBITDA 1 000 = 4.0 years (simplified, not DCF payback).
    let ratio = capex_to_ebitda_ratio(
        Money::from_units(4_000_000_000),
        Money::from_units(1_000_000_000),
    )
    .unwrap();
    assert!((ratio - 4.0).abs() < 1e-9);

    // Negative or zero EBITDA must return None (never a misleading positive/negative payback).
    assert!(capex_to_ebitda_ratio(
        Money::from_units(4_000_000_000),
        Money::from_units(-4_710_200_000),
    )
    .is_none());
    assert!(
        capex_to_ebitda_ratio(Money::from_units(4_000_000_000), Money::from_units(0)).is_none()
    );
}

#[test]
fn csv_injection_sanitization_and_boundary_mismatch_rejection() {
    assert_eq!(
        sanitize_csv_cell("=CMD|' /C calc'!A0"),
        "'=CMD|' /C calc'!A0"
    );
    assert_eq!(sanitize_csv_cell("+1+1"), "'+1+1");
    assert_eq!(sanitize_csv_cell("-100"), "'-100");
    assert_eq!(sanitize_csv_cell("@SUM(A1)"), "'@SUM(A1)");
    assert_eq!(
        sanitize_csv_cell(r#"Normal, "quoted""#),
        r#""Normal, ""quoted""""#
    );

    let mut bad = red_mud_scenarios(425.2, None);
    bad[1].currency = "USD".into();
    assert!(compare_scenarios(&bad).is_err());

    let cmp = compare_scenarios(&red_mud_scenarios(
        425.2,
        Some((100_000_000, 300_000_000, 400_000_000)),
    ))
    .unwrap();
    let csv = report_economics_csv(&cmp);
    assert!(csv.contains("scenario_id,name,currency"));
    assert!(csv.contains("A,Base pre-feasibility,RUB"));
}
