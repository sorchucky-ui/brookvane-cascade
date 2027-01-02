use brookvane_cascade::{audit, elements::lookup_phase_factor, parse, v2::PhysicalStatus, Verdict};
use serde_json::json;

#[test]
fn phase_conversion_registry_stoichiometry_is_accurate() {
    let fe2o3 = lookup_phase_factor("Fe", "Fe2O3").unwrap();
    assert!((fe2o3 - 1.429743).abs() < 1e-4);
    let sc2o3 = lookup_phase_factor("Sc", "Sc2O3").unwrap();
    assert!((sc2o3 - 1.533836).abs() < 1e-4);
    assert!(lookup_phase_factor("Fe", "Al2O3").is_err());
    assert!(lookup_phase_factor("Fe", "UnknownOxide").is_err());
}

#[test]
fn oxide_excess_9510t_negative_remaining_mass_is_diagnosed_as_fail() {
    // Spec v6 §5.3 & §5.4 control number:
    // Concentrate mass 127 118 t dry, declared oxides sum to 136 629 t (excess ~9 511 t).
    // Even if elemental fractions individually sum to <= 1.0, converting Fe->Fe2O3, Al->Al2O3,
    // Ti->TiO2, Si->SiO2 produces implied oxide mass > 127 118 t => negative remaining mass => FAIL!
    let fe2o3_f = lookup_phase_factor("Fe", "Fe2O3").unwrap();
    let al2o3_f = lookup_phase_factor("Al", "Al2O3").unwrap();
    let tio2_f = lookup_phase_factor("Ti", "TiO2").unwrap();

    // Target implied oxide sum = 136 629 t on 127 118 t stream (107.48202458% oxide mass):
    // Fe2O3 = 80% -> Fe = 0.80 / fe2o3_f (~55.95%)
    // Al2O3 = 20% -> Al = 0.20 / al2o3_f (~10.59%)
    // TiO2  = 7.482024575591183% -> Ti = 0.07482024575591183 / tio2_f (~4.48%)
    // Notice element fractions sum = ~71.0% (< 100%!), yet oxides sum = 136 629 t (> 127 118 t)!
    let fe_frac = 0.80 / fe2o3_f;
    let al_frac = 0.20 / al2o3_f;
    let ti_frac = (136_629.0 / 127_118.0 - 1.0) / tio2_f;

    let model = json!({
        "schema_version": 2,
        "basis": "mass",
        "tolerance": 1.0,
        "nodes": [{"id": "sep", "kind": "process"}],
        "flows": [
            {
                "id": "feed",
                "from": null,
                "to": "sep",
                "quantity": 127118.0,
                "unit": "t",
                "mass_basis": "dry",
                "components": [
                    {"element": "Fe", "fraction": fe_frac, "unit": "mass_fraction", "basis": "dry", "phase": "Fe2O3"},
                    {"element": "Al", "fraction": al_frac, "unit": "mass_fraction", "basis": "dry", "phase": "Al2O3"},
                    {"element": "Ti", "fraction": ti_frac, "unit": "mass_fraction", "basis": "dry", "phase": "TiO2"}
                ]
            },
            {
                "id": "concentrate",
                "from": "sep",
                "to": null,
                "quantity": 127118.0,
                "unit": "t",
                "mass_basis": "dry",
                "components": [
                    {"element": "Fe", "fraction": fe_frac, "unit": "mass_fraction", "basis": "dry", "phase": "Fe2O3"},
                    {"element": "Al", "fraction": al_frac, "unit": "mass_fraction", "basis": "dry", "phase": "Al2O3"},
                    {"element": "Ti", "fraction": ti_frac, "unit": "mass_fraction", "basis": "dry", "phase": "TiO2"}
                ]
            }
        ]
    });

    let r = audit(parse(&model.to_string()).unwrap()).unwrap();
    assert_eq!(r.overall, Verdict::Unbalanced);
    let v2a = r.v2_audit.as_ref().unwrap();
    assert_eq!(v2a.axes.physical_consistency, PhysicalStatus::Fail);

    let conc = v2a
        .composition_feasibility
        .iter()
        .find(|f| f.flow_id == "concentrate")
        .unwrap();
    assert!(!conc.feasible);
    // remaining_mass in kg = -9_511_000 kg (-9 511 t)
    let excess_tonnes = -conc.remaining_mass / 1000.0;
    assert!(
        (excess_tonnes - 9_511.0).abs() < 1.0,
        "expected ~9511 t excess, got {excess_tonnes}"
    );
    assert!(v2a
        .conflicts
        .iter()
        .any(|c| c.code == "composition_infeasible_negative_remaining_mass"));
}

#[test]
fn synthetic_red_mud_and_zsho_fixtures_audit_cleanly_across_all_elements() {
    let rm = parse(include_str!("../examples/synthetic-red-mud.json")).unwrap();
    let r_rm = audit(rm).unwrap();
    assert_eq!(r_rm.overall, Verdict::Balanced);
    let v2_rm = r_rm.v2_audit.as_ref().unwrap();
    assert_eq!(v2_rm.axes.physical_consistency, PhysicalStatus::Pass);
    assert_eq!(v2_rm.elemental_balances.len(), 5); // Al, Fe, Na, Sc, Ti
    for eb in &v2_rm.elemental_balances {
        assert_eq!(eb.status, PhysicalStatus::Pass, "element {}", eb.element);
    }
    assert!(v2_rm.composition_feasibility.iter().all(|f| f.feasible));

    let zsho = parse(include_str!("../examples/synthetic-zsho.json")).unwrap();
    let r_z = audit(zsho).unwrap();
    assert_eq!(r_z.overall, Verdict::Balanced);
    let v2_z = r_z.v2_audit.as_ref().unwrap();
    assert_eq!(v2_z.axes.physical_consistency, PhysicalStatus::Pass);
    assert_eq!(v2_z.elemental_balances.len(), 3); // Al, Fe, Si
    assert!(v2_z.composition_feasibility.iter().all(|f| f.feasible));
}
