use brookvane_cascade::{audit, evidence::diff_reports, parse, sha256};
use serde_json::json;

#[test]
fn evidence_registry_validates_sha256_dates_and_references() {
    let valid_hash = sha256::hex(b"primary-lab-protocol-v1");
    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 0.1,
        "evidence_registry": [
            {
                "id": "lab_01",
                "source": "Central Analytical Lab",
                "ref": "Protocol 2027-01-02 p.3",
                "date": "2027-01-02",
                "period_or_batch": "Batch-A",
                "method": "XRF",
                "lab_or_instrument": "Axios-XRF-01",
                "sha256": valid_hash,
                "status": "measured"
            }
        ],
        "nodes": [{"id": "sep", "kind": "process"}],
        "flows": [
            {
                "id": "feed",
                "from": null,
                "to": "sep",
                "quantity": 100.0,
                "unit": "t",
                "evidence": {"id": "lab_01", "source": "Central Analytical Lab", "status": "measured"}
            },
            {
                "id": "out",
                "from": "sep",
                "to": null,
                "quantity": 100.0,
                "unit": "t"
            }
        ]
    });

    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    let v2a = r.v2_audit.as_ref().unwrap();
    assert_eq!(v2a.manifest.evidence_record_count, 1);
    assert_eq!(v2a.manifest.model_sha256.len(), 64);
    assert!((v2a.evidence_coverage.external_input_confirmed_share - 1.0).abs() < 1e-9);
    assert!((v2a.evidence_coverage.external_input_measured_share - 1.0).abs() < 1e-9);
    assert!((v2a.evidence_coverage.external_output_confirmed_share - 0.0).abs() < 1e-9);
    assert_eq!(v2a.evidence_coverage.unverified_flow_ids, vec!["out"]);
    assert!(v2a
        .lineage
        .iter()
        .any(|l| l.target_id == "sep" && l.evidence_ids.contains(&"lab_01".to_string())));

    // Unknown evidence.id in registry must fail validation.
    let mut bad_ref = model.clone();
    bad_ref["flows"][0]["evidence"]["id"] = json!("missing_id");
    assert!(audit(parse(&bad_ref.to_string()).unwrap()).is_err());

    // Invalid sha256 must fail validation.
    let mut bad_hash = model.clone();
    bad_hash["evidence_registry"][0]["sha256"] = json!("not-a-hash");
    assert!(audit(parse(&bad_hash.to_string()).unwrap()).is_err());
}

#[test]
fn changing_one_measurement_produces_structured_descendant_diff() {
    let mut m1: serde_json::Value =
        serde_json::from_str(include_str!("../examples/synthetic-red-mud.json")).unwrap();
    let r1 = audit(parse(&m1.to_string()).unwrap()).unwrap();

    // Perturb a single measurement: increase rm_feed by +500 t.
    m1["flows"][0]["quantity"] = json!(600500.0);
    let r2 = audit(parse(&m1.to_string()).unwrap()).unwrap();

    let diff = diff_reports(&r1, &r2);
    assert!(diff.overall_changed);
    assert_eq!(diff.changed_flows.len(), 1);
    assert_eq!(diff.changed_flows[0].target_id, "rm_feed");
    assert!((diff.changed_flows[0].delta - 500_000.0).abs() < 1e-6);
    assert!(diff
        .affected_nodes
        .iter()
        .any(|n| n.target_id == "magnetic_sep"));
    assert!(diff.network_delta.is_some());
    assert_eq!(diff.affected_elements.len(), 5); // Al, Fe, Na, Sc, Ti all affected!
}
