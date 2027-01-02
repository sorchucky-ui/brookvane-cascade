use brookvane_cascade::economics::{
    format_money_for_language, parse_cbr_xml_daily, DisplayLanguage, FxRate, Money,
};
use brookvane_cascade::evidence::DataStatus;
use brookvane_cascade::{audit, parse};

const SAMPLE_CBR_XML_NOMINAL_10: &[u8] = br#"<?xml version="1.0" encoding="windows-1251"?>
<ValCurs Date="31.12.2026" name="Foreign Currency Market">
  <Valute ID="R01235">
    <NumCode>840</NumCode>
    <CharCode>USD</CharCode>
    <Nominal>1</Nominal>
    <Name>US Dollar</Name>
    <Value>83,0028</Value>
  </Valute>
  <Valute ID="R01375">
    <NumCode>156</NumCode>
    <CharCode>CNY</CharCode>
    <Nominal>10</Nominal>
    <Name>China Yuan</Name>
    <Value>124,2640</Value>
  </Valute>
</ValCurs>"#;

#[test]
fn parse_cbr_xml_respects_nominal_and_computes_sha256() {
    let rates = parse_cbr_xml_daily(
        SAMPLE_CBR_XML_NOMINAL_10,
        &["USD", "CNY"],
        "https://www.cbr.ru/scripts/XML_daily.asp?date_req=02/01/2027",
    )
    .unwrap();
    assert_eq!(rates.len(), 2);

    let usd = rates.iter().find(|r| r.currency == "USD").unwrap();
    assert_eq!(usd.nominal, 1);
    assert!((usd.rub_per_unit().unwrap() - 83.0028).abs() < 1e-9);
    assert_eq!(usd.date, "2026-12-31");
    assert_eq!(usd.status, Some(DataStatus::Measured));
    assert_eq!(usd.sha256.as_ref().unwrap().len(), 64);

    // CNY with Nominal = 10 and Value = 124.2640 => 12.4264 RUB per 1 CNY!
    let cny = rates.iter().find(|r| r.currency == "CNY").unwrap();
    assert_eq!(cny.nominal, 10);
    assert!((cny.rub_per_unit().unwrap() - 12.4264).abs() < 1e-9);
}

#[test]
fn control_rate_83_0028_rounding_and_language_switch_preserves_base_rub() {
    let rates = parse_cbr_xml_daily(
        SAMPLE_CBR_XML_NOMINAL_10,
        &["USD", "CNY"],
        "https://www.cbr.ru/scripts/XML_daily.asp?date_req=02/01/2027",
    )
    .unwrap();

    // Control number: 830 028 000 RUB at exact CBR 83.0028 RUB/USD = 10 000 000.00 USD!
    let base_rub = Money::from_units(830_028_000);
    let ru = format_money_for_language(base_rub, DisplayLanguage::Ru, &rates, 2);
    let en = format_money_for_language(base_rub, DisplayLanguage::En, &rates, 2);
    let zh = format_money_for_language(base_rub, DisplayLanguage::Zh, &rates, 2);

    // Switching language NEVER changes the underlying RUB Money in the model!
    assert_eq!(ru.source_rub, base_rub);
    assert_eq!(en.source_rub, base_rub);
    assert_eq!(zh.source_rub, base_rub);

    assert_eq!(ru.currency, "RUB");
    assert_eq!(ru.display, "830028000.00 ₽");

    assert_eq!(en.currency, "USD");
    assert_eq!(en.display, "10000000.00 USD");
    assert!(!en.rate_missing);

    assert_eq!(zh.currency, "CNY");
    assert!(zh.display.ends_with(" CNY"));
    // 830_028_000 / 12.4264 = 66795532.09296337 -> 66795532.09 CNY
    assert_eq!(zh.display, "66795532.09 CNY");
}

#[test]
fn missing_fx_rate_never_returns_zero_or_nan() {
    let base_rub = Money::from_units(100_000);
    let en = format_money_for_language(base_rub, DisplayLanguage::En, &[], 2);
    let zh = format_money_for_language(base_rub, DisplayLanguage::Zh, &[], 2);

    assert!(en.rate_missing);
    assert!(en.converted_value.is_none());
    assert!(en.display.contains("FX rate not set"));
    assert!(en.display.contains("100000.00 RUB"));
    assert!(!en.display.contains("NaN"));

    assert!(zh.rate_missing);
    assert!(zh.converted_value.is_none());
    assert!(zh.display.contains("未设置汇率"));
    assert!(zh.display.contains("100000.00 RUB"));
}

#[test]
fn explicit_contract_or_assumed_rate_override_preserves_status() {
    let override_rate = FxRate {
        currency: "USD".into(),
        nominal: 1,
        value_rub: 90.0,
        date: "2027-01-02".into(),
        source: "Offtake Contract #2027-01".into(),
        sha256: None,
        status: Some(DataStatus::Contract),
        evidence_id: None,
    };
    let d = format_money_for_language(
        Money::from_units(900),
        DisplayLanguage::En,
        &[override_rate],
        2,
    );
    assert_eq!(d.display, "10.00 USD");
    assert_eq!(d.rate_status, Some(DataStatus::Contract));
}

#[test]
fn synthetic_fixtures_carry_official_cbr_rates_and_scenarios() {
    for raw in [
        include_str!("../examples/synthetic-red-mud.json"),
        include_str!("../examples/synthetic-zsho.json"),
    ] {
        let rep = audit(parse(raw).unwrap()).unwrap();
        let v2a = rep.v2_audit.as_ref().unwrap();
        assert_eq!(v2a.fx_rates.len(), 2);
        assert!(v2a.scenario_comparison.is_some());
    }
}
