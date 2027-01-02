use brookvane_cascade::{audit, parse, profiles, v2::convert_to_v2};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: Option<&str>) -> std::process::Output {
    let mut p = Command::new(env!("CARGO_BIN_EXE_brookvane-cascade"));
    p.current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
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

fn v1() -> Value {
    serde_json::from_str(include_str!("../examples/synthetic.json")).unwrap()
}
fn v2() -> Value {
    serde_json::from_str(include_str!("../examples/synthetic-v2.json")).unwrap()
}
fn check(v: &Value) -> Result<brookvane_cascade::Report, String> {
    audit(parse(&v.to_string())?)
}
fn report(v: &Value) -> Value {
    serde_json::to_value(check(v).unwrap()).unwrap()
}
fn mass_report(v: &Value) -> Value {
    let mut r = report(v);
    r.as_object_mut().unwrap().remove("v2_audit");
    r
}

#[test]
fn v1_cli_matches_recorded_0_2_1_output() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/v1-baseline.json")).unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        let args: Vec<&str> = c["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        let out = run(&args, c.get("stdin").and_then(Value::as_str));
        assert_eq!(
            out.status.code(),
            Some(c["exit"].as_i64().unwrap() as i32),
            "{args:?}"
        );
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            c["stdout"].as_str().unwrap(),
            "{args:?}"
        );
        assert_eq!(
            String::from_utf8(out.stderr).unwrap(),
            c["stderr"].as_str().unwrap(),
            "{args:?}"
        );
    }
}

#[test]
fn conversion_changes_only_schema_version() {
    let mut original = v1();
    original["flows"][0]["quantity"] = json!(1.23456789012345);
    original["flows"][1]["uncertainty"] = json!(0.125);
    original["relative_tolerance"] = json!(0.001);

    let before = serde_json::to_value(parse(&original.to_string()).unwrap()).unwrap();
    let converted = convert_to_v2(parse(&original.to_string()).unwrap()).unwrap();
    let mut after = serde_json::to_value(converted).unwrap();
    assert_eq!(after["schema_version"], 2);
    after["schema_version"] = json!(1);
    assert_eq!(before, after);
    assert!(before.get("profiles").is_none());
    assert!(before.get("facilities").is_none());
    for flow in before["flows"].as_array().unwrap() {
        assert!(flow.get("class").is_none());
    }

    let out = run(
        &["convert", "examples/synthetic.json", "--to-schema", "2"],
        None,
    );
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty());
    let mut converted: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(converted["schema_version"], 2);
    assert_eq!(mass_report(&converted), mass_report(&v1()));
    assert!(report(&converted).get("v2_audit").is_some());
    assert!(report(&v1()).get("v2_audit").is_none());
    converted["schema_version"] = json!(1);
    let plain = run(&["convert", "examples/synthetic.json"], None);
    assert_eq!(
        converted,
        serde_json::from_slice::<Value>(&plain.stdout).unwrap()
    );

    let csv = run(
        &[
            "convert",
            "examples/synthetic.csv",
            "--input",
            "csv",
            "--basis",
            "mass",
            "--tolerance",
            "0.1",
            "--to-schema",
            "2",
        ],
        None,
    );
    assert_eq!(csv.status.code(), Some(0));
    let csv: Value = serde_json::from_slice(&csv.stdout).unwrap();
    assert_eq!(mass_report(&csv), mass_report(&v1()));

    let again = run(
        &["convert", "examples/synthetic-v2.json", "--to-schema", "2"],
        None,
    );
    let plain = run(&["convert", "examples/synthetic-v2.json"], None);
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(again.stdout, plain.stdout);

    let down = run(
        &["convert", "examples/synthetic-v2.json", "--to-schema", "1"],
        None,
    );
    assert_eq!(down.status.code(), Some(2));
}

#[test]
fn conversion_preserves_all_v2_metadata() {
    let input = v2();
    let out = run(
        &["convert", "-", "--to-schema", "2"],
        Some(&input.to_string()),
    );
    assert_eq!(out.status.code(), Some(0));
    let output: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(output["profiles"], input["profiles"]);
    assert_eq!(output["facilities"].as_array().unwrap().len(), 1);
    assert_eq!(
        output["flows"][0]["components"],
        input["flows"][0]["components"]
    );
    assert_eq!(output["flows"][0]["moisture"]["fraction"], json!(0.08));
    assert_eq!(output["flows"][0]["quantity"], json!(1.0));
    assert_eq!(output["flows"].as_array().unwrap().len(), 3);
    // Unknown composition remains unknown after serialization.
    assert!(output["flows"][1]["components"][0]
        .get("fraction")
        .is_none());
}

#[test]
fn v2_metadata_does_not_change_mass_balance() {
    let enriched = v2();
    let mut plain = enriched.clone();
    plain.as_object_mut().unwrap().remove("facilities");
    plain.as_object_mut().unwrap().remove("profiles");
    plain["nodes"][0].as_object_mut().unwrap().remove("kind");
    for flow in plain["flows"].as_array_mut().unwrap() {
        for key in [
            "class",
            "hazard",
            "codes",
            "components",
            "radioactivity",
            "moisture",
            "evidence",
        ] {
            flow.as_object_mut().unwrap().remove(key);
        }
    }
    assert_eq!(mass_report(&enriched), mass_report(&plain));
    plain["schema_version"] = json!(1);
    assert_eq!(mass_report(&enriched), mass_report(&plain));
    // Enriched v2 report carries independent verdict axes and detects unknown Au composition.
    let enriched_report = report(&enriched);
    assert_eq!(
        enriched_report["v2_audit"]["axes"]["physical_consistency"],
        json!("incomplete")
    );
    assert_eq!(
        enriched_report["v2_audit"]["axes"]["data_quality"],
        json!("partial")
    );
    assert_eq!(
        enriched_report["v2_audit"]["axes"]["regulatory_applicability"],
        json!("applicable")
    );
    assert_eq!(
        enriched_report["v2_audit"]["axes"]["not_a_legal_assessment"],
        json!(true)
    );

    let mut nulls = enriched.clone();
    for key in [
        "class",
        "hazard",
        "codes",
        "components",
        "radioactivity",
        "moisture",
        "evidence",
    ] {
        nulls["flows"][0][key] = Value::Null;
    }
    assert!(check(&nulls).is_ok());
}

#[test]
fn all_flow_classes_and_component_states_are_accepted() {
    for class in brookvane_cascade::v2::FlowClass::VALUES {
        let mut m = v2();
        m["flows"][0]["class"] = json!(class);
        assert!(check(&m).is_ok(), "{class}");
    }
    let mut m = v2();
    m["flows"][0]["components"] = json!([
        {"element":"Au","fraction":0,"unit":"mass_fraction"},
        {"element":"Ag","unit":"mass_fraction","status":"unknown"},
        {"element":"Pt","unit":"mass_fraction","status":"below_detection","detection_limit":0.0001}
    ]);
    assert!(check(&m).is_ok());
}

#[test]
fn invalid_v2_metadata_is_rejected() {
    let invalid = vec![
        ("/flows/0/class", json!("ore")),
        ("/flows/0/hazard", json!("dangerous")),
        (
            "/flows/0/hazard",
            json!({"category":"hazardous","national_codes":{"ru":"VI"}}),
        ),
        ("/flows/0/codes", json!({"ru_fkko":""})),
        ("/flows/0/codes", json!({"other":"123"})),
        ("/flows/0/codes", json!([null, null, null])),
        (
            "/flows/0/components",
            json!([{"element":"Xx","fraction":0.1,"unit":"mass_fraction"}]),
        ),
        (
            "/flows/0/components",
            json!([{"element":"Au","fraction":-0.1,"unit":"mass_fraction"}]),
        ),
        (
            "/flows/0/components",
            json!([{"element":"Au","fraction":1.1,"unit":"mass_fraction"}]),
        ),
        (
            "/flows/0/components",
            json!([{"element":"Au","fraction":0.1,"unit":"percent"}]),
        ),
        (
            "/flows/0/components",
            json!([
                {"element":"Au","fraction":0.1,"unit":"mass_fraction"},
                {"element":"Au","fraction":0.2,"unit":"mass_fraction"}
            ]),
        ),
        (
            "/flows/0/components",
            json!([
                {"element":"Au","fraction":0.6,"unit":"mass_fraction"},
                {"element":"Ag","fraction":0.6,"unit":"mass_fraction"}
            ]),
        ),
        (
            "/flows/0/components",
            json!([{"element":"Au","unit":"mass_fraction","status":"below_detection"}]),
        ),
        (
            "/flows/0/components",
            json!([{"element":"Au","fraction":0,"unit":"mass_fraction","status":"unknown"}]),
        ),
        ("/flows/0/components", json!([["Au", 0.1, "mass_fraction"]])),
        ("/flows/0/radioactivity", json!({"u_bq_g":-1})),
        ("/flows/0/moisture", json!({"fraction":1.01})),
        (
            "/flows/0/moisture",
            json!({"fraction":0.1,"basis":"dry_mass"}),
        ),
        ("/flows/0/moisture", json!([0.1])),
        ("/flows/0/evidence", json!({"source":" "})),
        ("/flows/0/evidence", json!({"ref":"ticket"})),
        ("/nodes/0/kind", json!("factory")),
        (
            "/facilities",
            json!([{"id":"a","kind":"landfill"},{"id":"a","kind":"landfill"}]),
        ),
        (
            "/facilities",
            json!([{"id":"a","kind":"landfill","node":"missing"}]),
        ),
        ("/profiles", json!({"jurisdictions":["xx"]})),
        ("/profiles", json!({"sectors":["unknown"]})),
        ("/profiles", json!({"jurisdictions":["ru","ru"]})),
        ("/profiles", json!({"sectors":["mining","mining"]})),
    ];
    for (path, value) in invalid {
        let mut m = v2();
        *m.pointer_mut(path).unwrap() = value.clone();
        assert!(check(&m).is_err(), "{path} = {value}");
    }
}

#[test]
fn schema_versions_are_strict() {
    let mut m = v2();
    m["schema_version"] = json!(1);
    assert!(check(&m).is_err());

    let mut m = v1();
    m["profiles"] = Value::Null;
    assert!(check(&m).is_err());

    let mut m = v2();
    m["schema_version"] = json!(3);
    assert!(check(&m).unwrap_err().contains("schema_version"));

    let duplicate = v2().to_string().replacen(
        "\"schema_version\":2",
        "\"schema_version\":1,\"schema_version\":2",
        1,
    );
    assert!(parse(&duplicate).is_err());

    let mut model = parse(&v2().to_string()).unwrap();
    model.schema_version = 1;
    assert!(audit(model).is_err());
}

#[test]
fn all_profiles_load_and_every_regulation_has_source_and_status() {
    let all = profiles::load_all().unwrap();
    assert_eq!(all.len(), 11);
    let mut ids = BTreeSet::new();
    for p in &all {
        let dir = match p.profile.kind {
            profiles::ProfileKind::Jurisdiction => "jurisdictions",
            profiles::ProfileKind::Sector => "sectors",
        };
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("profiles")
            .join(dir)
            .join(format!("{}.json", p.profile.id));
        let text = std::fs::read_to_string(path).unwrap();
        let raw: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(p.sha256, brookvane_cascade::sha256::hex(text.as_bytes()));
        assert_eq!(p.sha256.len(), 64);
        assert!(!p.profile.version.is_empty());
        for r in raw["regulations"].as_array().unwrap() {
            let url = r["source_url"].as_str().unwrap_or("");
            assert!(
                url.starts_with("https://") || url.starts_with("http://"),
                "{}",
                r["id"]
            );
            assert!(
                !r["status"].as_str().unwrap_or("").is_empty(),
                "{}",
                r["id"]
            );
            assert!(ids.insert(r["id"].as_str().unwrap().to_string()));
        }
        for rate in &p.profile.payment_rates {
            assert!(rate.value.is_none());
        }
    }
    let generic = profiles::load(profiles::ProfileKind::Jurisdiction, "generic").unwrap();
    assert!(generic.profile.regulations.is_empty());
    let selection = profiles::select(&["generic".into()], &[]).unwrap();
    assert!(selection.regulations.is_empty());
}

#[test]
fn profile_validation_rejects_missing_source_status_and_default_rates() {
    let original: Value =
        serde_json::from_str(include_str!("../profiles/jurisdictions/ru.json")).unwrap();

    let mut p = original.clone();
    p["regulations"][0]
        .as_object_mut()
        .unwrap()
        .remove("source_url");
    assert!(profiles::parse_profile(&p.to_string()).is_err());

    let mut p = original.clone();
    p["regulations"][0]["source_url"] = json!("");
    assert!(profiles::parse_profile(&p.to_string()).is_err());

    let mut p = original.clone();
    p["regulations"][0]
        .as_object_mut()
        .unwrap()
        .remove("status");
    assert!(profiles::parse_profile(&p.to_string()).is_err());

    let mut p = original.clone();
    p["regulations"][0]["status"] = json!("draft");
    assert!(profiles::parse_profile(&p.to_string()).is_err());

    let mut p = original.clone();
    p["payment_rates"][0]["value"] = json!(1);
    assert!(profiles::parse_profile(&p.to_string()).is_err());

    let mut p = original;
    p["regulations"][0]["effective_date"] = json!("2027-02-29");
    assert!(profiles::parse_profile(&p.to_string()).is_err());
}

#[test]
fn cli_lists_and_shows_profiles() {
    let list = run(&["profiles", "list", "--format", "json"], None);
    assert_eq!(list.status.code(), Some(0));
    let list: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 11);

    for j in brookvane_cascade::v2::Jurisdiction::VALUES {
        let out = run(&["profiles", "show", "--jurisdiction", j], None);
        assert_eq!(out.status.code(), Some(0), "{j}");
        assert!(String::from_utf8_lossy(&out.stdout).contains(profiles::DISCLAIMER));
        for s in brookvane_cascade::v2::Sector::VALUES {
            let out = run(
                &[
                    "profiles",
                    "show",
                    "--jurisdiction",
                    j,
                    "--sector",
                    s,
                    "--format",
                    "json",
                ],
                None,
            );
            assert_eq!(out.status.code(), Some(0), "{j} {s}");
            let data: Value = serde_json::from_slice(&out.stdout).unwrap();
            for r in data["regulations"].as_array().unwrap() {
                let owner = r["profile"].as_str().unwrap();
                let shared = matches!(r["id"].as_str(), Some("intl-gri-306" | "intl-ifrs-s1-s2"));
                assert!(owner == *j || owner == *s || shared, "{j} {s}: {}", r["id"]);
            }
        }
    }
    let direct = run(&["profiles", "show", "mining", "--format", "json"], None);
    assert_eq!(direct.status.code(), Some(0));
    let direct: Value = serde_json::from_slice(&direct.stdout).unwrap();
    assert_eq!(direct["id"], "mining");
}

#[test]
fn profile_options_preserve_balance_output_and_exit_codes() {
    for (file, code) in [
        ("examples/synthetic.json", 0),
        ("examples/uncertain.json", 3),
    ] {
        for format in ["text", "json", "csv", "flows-csv", "dot", "mermaid"] {
            let plain = run(&["audit", file, "--format", format], None);
            assert_eq!(plain.status.code(), Some(code));
            assert!(plain.stderr.is_empty());
            let selected = run(
                &[
                    "audit",
                    file,
                    "--format",
                    format,
                    "--jurisdiction",
                    "eu",
                    "--sector=mining",
                ],
                None,
            );
            assert_eq!(selected.status.code(), Some(code));
            assert_eq!(selected.stdout, plain.stdout);
            let err = String::from_utf8(selected.stderr).unwrap();
            assert!(err.contains("eu-esrs-2026-1563"));
        }
    }
    let implicit = run(&["audit", "examples/synthetic-v2.json"], None);
    assert_eq!(implicit.status.code(), Some(0));
    assert!(implicit.stderr.is_empty());

    let mut unbalanced = v1();
    unbalanced["flows"][4]["quantity"] = json!(40);
    let out = run(
        &["audit", "-", "--jurisdiction", "ru"],
        Some(&unbalanced.to_string()),
    );
    assert_eq!(out.status.code(), Some(1));

    for args in [
        vec!["audit", "examples/synthetic.json", "--jurisdiction", "xx"],
        vec!["audit", "examples/synthetic.json", "--sector", "xx"],
        vec!["audit", "examples/synthetic.json", "--sector", ""],
        vec![
            "audit",
            "examples/synthetic.json",
            "--jurisdiction",
            "ru",
            "--jurisdiction",
            "ru",
        ],
        vec!["profiles", "show", "missing"],
        vec!["profiles", "show"],
        vec!["schema", "--schema", "3"],
    ] {
        let out = run(&args, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn schema_command_exposes_both_versions() {
    let combined = run(&["schema"], None);
    let combined: Value = serde_json::from_slice(&combined.stdout).unwrap();
    assert_eq!(
        combined["properties"]["schema_version"]["enum"],
        json!([1, 2])
    );
    for (version, expected) in [
        ("1", brookvane_cascade::MODEL_SCHEMA_V1),
        ("2", brookvane_cascade::MODEL_SCHEMA_V2),
    ] {
        let out = run(&["schema", "--schema", version], None);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
    }
}

#[test]
fn shared_international_standards_are_listed_for_every_jurisdiction_and_sector() {
    let ids = |args: &[&str]| -> Vec<String> {
        let out = run(args, None);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        let data: Value = serde_json::from_slice(&out.stdout).unwrap();
        data["regulations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_string())
            .collect()
    };
    let shared = ["intl-gri-306", "intl-ifrs-s1-s2"];
    for j in ["ru", "cn", "eu", "us"] {
        let listed = ids(&["profiles", "show", "--jurisdiction", j, "--format", "json"]);
        for s in shared {
            assert!(listed.iter().any(|id| id == s), "{j}: {s}");
        }
        for sector in brookvane_cascade::v2::Sector::VALUES {
            let listed = ids(&[
                "profiles",
                "show",
                "--jurisdiction",
                j,
                "--sector",
                sector,
                "--format",
                "json",
            ]);
            for s in shared {
                assert!(listed.iter().any(|id| id == s), "{j} {sector}: {s}");
            }
        }
    }
    for sector in brookvane_cascade::v2::Sector::VALUES {
        let listed = ids(&["profiles", "show", "--sector", sector, "--format", "json"]);
        for s in shared {
            assert!(listed.iter().any(|id| id == s), "{sector}: {s}");
        }
    }
    let generic = ids(&[
        "profiles",
        "show",
        "--jurisdiction",
        "generic",
        "--format",
        "json",
    ]);
    assert!(generic.is_empty());
}

#[test]
fn p0_case1_elemental_output_exceeds_input_is_not_balanced() {
    // Total mass is balanced (1000 kg in = 900 + 100 kg out),
    // but Au output (0.024 kg) is double the Au input (0.012 kg) — well below bulk tolerance 0.1 kg.
    let mut m = v2();
    m["flows"][0]["components"] = json!([
        {"element": "Au", "fraction": 1.2e-5, "unit": "mass_fraction", "status": "known"}
    ]);
    m["flows"][1]["components"] = json!([
        {"element": "Au", "fraction": 2.6666666667e-5, "unit": "mass_fraction", "status": "known"}
    ]);
    m["flows"][2]["components"] = json!([
        {"element": "Au", "fraction": 0.0, "unit": "mass_fraction", "status": "known"}
    ]);

    let r = check(&m).unwrap();
    assert_eq!(r.overall, brookvane_cascade::Verdict::Unbalanced);
    let v2a = r.v2_audit.as_ref().unwrap();
    assert_eq!(
        v2a.axes.physical_consistency,
        brookvane_cascade::v2::PhysicalStatus::Fail
    );
    assert_eq!(v2a.elemental_balances.len(), 1);
    assert_eq!(v2a.elemental_balances[0].element, "Au");
    assert_eq!(
        v2a.elemental_balances[0].status,
        brookvane_cascade::v2::PhysicalStatus::Fail
    );

    // CLI must also exit non-zero (1 = unbalanced), never 0 / balanced.
    let out = run(&["audit", "-", "--format", "json"], Some(&m.to_string()));
    assert_eq!(out.status.code(), Some(1));
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["overall"], json!("unbalanced"));
    assert_eq!(
        parsed["v2_audit"]["axes"]["physical_consistency"],
        json!("fail")
    );
}

#[test]
fn p0_case2_full_moisture_with_positive_component_rejected() {
    // 100% water with positive dry component (Au > 0) is physically impossible.
    let mut m = v2();
    m["flows"][0]["moisture"] = json!({"fraction": 1.0, "basis": "wet_mass"});
    m["flows"][0]["components"] = json!([
        {"element": "Au", "fraction": 0.001, "unit": "mass_fraction"}
    ]);
    let err = check(&m).unwrap_err();
    assert!(
        err.contains("100% moisture"),
        "unexpected error message: {err}"
    );
    let out = run(&["audit", "-"], Some(&m.to_string()));
    assert_eq!(out.status.code(), Some(2));

    // Moisture + known components > 1.0 is also physically impossible.
    let mut m2 = v2();
    m2["flows"][0]["moisture"] = json!({"fraction": 0.95, "basis": "wet_mass"});
    m2["flows"][0]["components"] = json!([
        {"element": "Fe", "fraction": 0.10, "unit": "mass_fraction"}
    ]);
    assert!(check(&m2).is_err());

    // 100% moisture with zero component fraction is allowed.
    let mut m3 = v2();
    m3["flows"][0]["moisture"] = json!({"fraction": 1.0, "basis": "wet_mass"});
    m3["flows"][0]["components"] = json!([
        {"element": "Au", "fraction": 0.0, "unit": "mass_fraction"}
    ]);
    assert!(check(&m3).is_ok());
}

#[test]
fn p0_case3_non_hazardous_with_ru_class_i_is_conflict() {
    let mut m = v2();
    m["flows"][2]["hazard"] = json!({
        "category": "non_hazardous",
        "national_codes": { "ru": "I" }
    });

    let r = check(&m).unwrap();
    assert_eq!(r.overall, brookvane_cascade::Verdict::Unbalanced);
    let v2a = r.v2_audit.as_ref().unwrap();
    assert_eq!(
        v2a.axes.regulatory_applicability,
        brookvane_cascade::v2::RegulatoryStatus::Conflict
    );
    assert!(v2a
        .conflicts
        .iter()
        .any(|c| c.code == "hazard_classification_conflict"
            && c.flow_id.as_deref() == Some("residual")));

    let out = run(&["audit", "-", "--format", "json"], Some(&m.to_string()));
    assert_eq!(out.status.code(), Some(1));
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["overall"], json!("unbalanced"));
    assert_eq!(
        parsed["v2_audit"]["axes"]["regulatory_applicability"],
        json!("conflict")
    );

    // Radioactive waste = true with non_hazardous also triggers conflict.
    let mut m_rad = v2();
    m_rad["flows"][1]["radioactivity"] = json!({"radioactive_waste": true});
    let r_rad = check(&m_rad).unwrap();
    assert_eq!(r_rad.overall, brookvane_cascade::Verdict::Unbalanced);
    assert_eq!(
        r_rad
            .v2_audit
            .as_ref()
            .unwrap()
            .axes
            .regulatory_applicability,
        brookvane_cascade::v2::RegulatoryStatus::Conflict
    );
}

#[test]
fn p0_balanced_elemental_pass_and_below_detection_interval() {
    // Exact elemental conservation: 1000 kg * 0.01 = 10 kg Fe in;
    // 900 kg * (9/900) + 100 kg * 0.01 = 9 + 1 = 10 kg Fe out.
    let mut m = v2();
    m["flows"][0]["components"] = json!([
        {"element": "Fe", "fraction": 0.01, "unit": "mass_fraction", "status": "known"}
    ]);
    m["flows"][1]["components"] = json!([
        {"element": "Fe", "fraction": 0.01, "unit": "mass_fraction", "status": "known"}
    ]);
    m["flows"][2]["components"] = json!([
        {"element": "Fe", "fraction": 0.01, "unit": "mass_fraction", "status": "known"}
    ]);
    let r = check(&m).unwrap();
    assert_eq!(r.overall, brookvane_cascade::Verdict::Balanced);
    assert_eq!(
        r.v2_audit.as_ref().unwrap().axes.physical_consistency,
        brookvane_cascade::v2::PhysicalStatus::Pass
    );

    // Below detection limit [0, LOD]: input = 0.05 kg, output = 0.04 kg + <LOD(0.0002 * 100 = 0.02 kg)
    // => output interval [0.04, 0.06], residual [-0.01, +0.01] straddles 0 => possible!
    let mut m_lod = v2();
    m_lod["flows"][0]["components"] = json!([
        {"element": "Sc", "fraction": 0.00005, "unit": "mass_fraction", "status": "known"}
    ]);
    m_lod["flows"][1]["components"] = json!([
        {"element": "Sc", "fraction": 0.04 / 900.0, "unit": "mass_fraction", "status": "known"}
    ]);
    m_lod["flows"][2]["components"] = json!([
        {"element": "Sc", "unit": "mass_fraction", "status": "below_detection", "detection_limit": 0.0002}
    ]);
    let r_lod = check(&m_lod).unwrap();
    assert_eq!(r_lod.overall, brookvane_cascade::Verdict::PossibleBalance);
    assert_eq!(
        r_lod.v2_audit.as_ref().unwrap().axes.physical_consistency,
        brookvane_cascade::v2::PhysicalStatus::Possible
    );
}
