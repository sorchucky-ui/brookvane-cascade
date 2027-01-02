//! Phase/oxide stoichiometry conversion registry and stream composition feasibility checks.

use serde::Serialize;

/// Entry in the stoichiometric conversion registry mapping a chemical element to an oxide/phase.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseConversion {
    pub phase: &'static str,
    pub element: &'static str,
    /// Ratio: molar_mass(phase) / (stoichiometric_count * atomic_mass(element)).
    pub oxide_per_element: f64,
    pub formula_note: &'static str,
}

/// Built-in stoichiometric conversion registry (IUPAC standard atomic weights).
pub const PHASE_REGISTRY: &[PhaseConversion] = &[
    PhaseConversion {
        phase: "Fe2O3",
        element: "Fe",
        oxide_per_element: 159.688 / (2.0 * 55.845),
        formula_note: "Fe2O3 / (2 * Fe)",
    },
    PhaseConversion {
        phase: "Fe3O4",
        element: "Fe",
        oxide_per_element: 231.533 / (3.0 * 55.845),
        formula_note: "Fe3O4 / (3 * Fe)",
    },
    PhaseConversion {
        phase: "FeO",
        element: "Fe",
        oxide_per_element: 71.844 / 55.845,
        formula_note: "FeO / Fe",
    },
    PhaseConversion {
        phase: "Al2O3",
        element: "Al",
        oxide_per_element: 101.961 / (2.0 * 26.9815385),
        formula_note: "Al2O3 / (2 * Al)",
    },
    PhaseConversion {
        phase: "TiO2",
        element: "Ti",
        oxide_per_element: 79.866 / 47.867,
        formula_note: "TiO2 / Ti",
    },
    PhaseConversion {
        phase: "Na2O",
        element: "Na",
        oxide_per_element: 61.9789 / (2.0 * 22.989769),
        formula_note: "Na2O / (2 * Na)",
    },
    PhaseConversion {
        phase: "Sc2O3",
        element: "Sc",
        oxide_per_element: 137.910 / (2.0 * 44.955908),
        formula_note: "Sc2O3 / (2 * Sc)",
    },
    PhaseConversion {
        phase: "SiO2",
        element: "Si",
        oxide_per_element: 60.084 / 28.085,
        formula_note: "SiO2 / Si",
    },
    PhaseConversion {
        phase: "CaO",
        element: "Ca",
        oxide_per_element: 56.077 / 40.078,
        formula_note: "CaO / Ca",
    },
    PhaseConversion {
        phase: "MgO",
        element: "Mg",
        oxide_per_element: 40.304 / 24.305,
        formula_note: "MgO / Mg",
    },
    PhaseConversion {
        phase: "K2O",
        element: "K",
        oxide_per_element: 94.196 / (2.0 * 39.0983),
        formula_note: "K2O / (2 * K)",
    },
    PhaseConversion {
        phase: "MnO",
        element: "Mn",
        oxide_per_element: 70.937 / 54.938,
        formula_note: "MnO / Mn",
    },
    PhaseConversion {
        phase: "P2O5",
        element: "P",
        oxide_per_element: 141.944 / (2.0 * 30.973762),
        formula_note: "P2O5 / (2 * P)",
    },
    PhaseConversion {
        phase: "SO3",
        element: "S",
        oxide_per_element: 80.064 / 32.06,
        formula_note: "SO3 / S",
    },
];

/// Look up a phase/oxide conversion factor for a given chemical element.
/// Returns `Ok(1.0)` for `"elemental"`, `Ok(factor)` for a matching registry entry,
/// or `Err` if the phase is unknown or does not match the element.
pub fn lookup_phase_factor(element: &str, phase: &str) -> Result<f64, String> {
    if phase == "elemental" {
        return Ok(1.0);
    }
    if let Some(entry) = PHASE_REGISTRY.iter().find(|p| p.phase == phase) {
        if entry.element == element {
            Ok(entry.oxide_per_element)
        } else {
            Err(format!(
                "phase {:?} belongs to element {}, not {}",
                phase, entry.element, element
            ))
        }
    } else {
        Err(format!(
            "unknown phase/oxide {:?} in conversion registry",
            phase
        ))
    }
}

/// Physical feasibility check for a single stream's declared component/phase composition.
#[derive(Debug, Clone, Serialize)]
pub struct FlowCompositionFeasibility {
    pub flow_id: String,
    pub available_mass: f64,
    pub known_element_mass_sum: f64,
    pub implied_phase_mass_sum: f64,
    /// `available_mass - implied_phase_mass_sum`. Negative means physically impossible composition.
    pub remaining_mass: f64,
    pub feasible: bool,
}
