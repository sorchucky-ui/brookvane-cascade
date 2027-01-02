//! Schema v2 metadata, physical/regulatory consistency checks, and independent verdict axes.

use crate::{valid_id, Model};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
        }
        impl $name {
            /// All accepted JSON and CLI values.
            pub const VALUES: &'static [&'static str] = &[$($text),+];
            /// Canonical string representation.
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }
    };
}

string_enum!(
    /// Jurisdiction-independent flow classification.
    FlowClass {
        PrimaryMaterial => "primary_material",
        SecondaryMaterial => "secondary_material",
        PreparationForReuse => "preparation_for_reuse",
        Recycling => "recycling",
        OtherRecovery => "other_recovery",
        EnergyRecovery => "energy_recovery",
        Incineration => "incineration",
        Landfill => "landfill",
        Storage => "storage",
        Backfill => "backfill",
        Loss => "loss",
        UnknownDestination => "unknown_destination",
        Product => "product",
        Internal => "internal",
    }
);

string_enum!(
    /// Hazard category declared by the user.
    HazardCategory {
        Hazardous => "hazardous",
        NonHazardous => "non_hazardous",
        Radioactive => "radioactive",
        Unknown => "unknown",
    }
);

string_enum!(
    /// Kind of a process node or facility.
    NodeKind {
        Process => "process",
        Stockpile => "stockpile",
        TailingsStorage => "tailings_storage",
        Landfill => "landfill",
        Boundary => "boundary",
    }
);

string_enum!(
    /// Supported jurisdictions.
    Jurisdiction {
        Ru => "ru",
        Cn => "cn",
        Eu => "eu",
        Us => "us",
        Generic => "generic",
    }
);

string_enum!(
    /// Supported industry sectors.
    Sector {
        Mining => "mining",
        Precious => "precious",
        Ree => "ree",
        Metals => "metals",
        Batteries => "batteries",
        AshConstructionPlastics => "ash-construction-plastics",
    }
);

/// National hazard classifications.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NationalHazardCodes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ru: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eu: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub us: Option<String>,
}

/// Hazard category with national classifications.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HazardDetail {
    pub category: HazardCategory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_codes: Option<NationalHazardCodes>,
}

/// A simple category or a category with national codes.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Hazard {
    Category(HazardCategory),
    Detailed(HazardDetail),
}

/// Waste classification codes supplied by the user.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Codes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ru_fkko: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eu_low: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn_code: Option<String>,
}

string_enum!(
    /// Mass basis for a flow quantity or component fraction.
    MassBasis {
        Wet => "wet",
        Dry => "dry",
    }
);

/// Opening and closing inventory for a node over the accounting period.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stock {
    pub opening: f64,
    pub closing: f64,
    pub unit: String,
    #[serde(default)]
    pub opening_uncertainty: f64,
    #[serde(default)]
    pub closing_uncertainty: f64,
    /// Optional chemical composition of the node stock for elemental balance accounting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<Component>>,
}

string_enum!(
    /// Unit of an element fraction.
    ComponentUnit {
        MassFraction => "mass_fraction",
        Ppm => "ppm",
    }
);
string_enum!(
    /// Knowledge status of an element fraction.
    ComponentStatus {
        Known => "known",
        Unknown => "unknown",
        BelowDetection => "below_detection",
    }
);

/// Element content on the as-is mass basis.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    /// Chemical element symbol, for example Au.
    pub element: String,
    /// Mass fraction in [0, 1] (or ppm in [0, 1e6]). Missing or null means unknown, never zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraction: Option<f64>,
    pub unit: ComponentUnit,
    /// Optional wet/dry basis for this component fraction (defaults to wet/as-is).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<MassBasis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ComponentStatus>,
    /// Upper bound for a below-detection measurement in the same unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detection_limit: Option<f64>,
    /// Optional chemical phase or oxide from the conversion registry (e.g. "Fe2O3", "Sc2O3", "elemental").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// When true, `fraction` is expressed as the declared phase/oxide mass fraction rather than elemental mass fraction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_oxide: Option<bool>,
    /// Optional product purity in (0, 1].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purity: Option<f64>,
}

/// Informational radioactivity data; no regulatory classification is inferred.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Radioactivity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_bq_g: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub th_bq_g: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radioactive_waste: Option<bool>,
}

string_enum!(
    /// Basis of a moisture value.
    MoistureBasis { WetMass => "wet_mass" }
);

/// Separate informational moisture value. It does not change flow quantity.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Moisture {
    /// Water mass divided by as-is mass, in [0, 1]; null means unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraction: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<MoistureBasis>,
}

/// Source of a recorded flow.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub source: String,
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_or_batch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lab_or_instrument: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::evidence::DataStatus>,
}

/// Facility associated with the model.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Facility {
    pub id: String,
    pub kind: NodeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consequence_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

/// Explicit profile selection stored in a v2 model.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSelection {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jurisdictions: Vec<Jurisdiction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sectors: Vec<Sector>,
}

const ELEMENTS: &str = "H He Li Be B C N O F Ne Na Mg Al Si P S Cl Ar K Ca Sc Ti V Cr Mn Fe Co Ni Cu Zn Ga Ge As Se Br Kr Rb Sr Y Zr Nb Mo Tc Ru Rh Pd Ag Cd In Sn Sb Te I Xe Cs Ba La Ce Pr Nd Pm Sm Eu Gd Tb Dy Ho Er Tm Yb Lu Hf Ta W Re Os Ir Pt Au Hg Tl Pb Bi Po At Rn Fr Ra Ac Th Pa U Np Pu Am Cm Bk Cf Es Fm Md No Lr Rf Db Sg Bh Hs Mt Ds Rg Cn Nh Fl Mc Lv Ts Og";

fn text(value: &Option<String>, field: &str) -> Result<(), String> {
    if let Some(v) = value {
        if v.trim().is_empty() || v.chars().any(char::is_control) {
            return Err(format!(
                "{field} must be a non-empty string without control characters"
            ));
        }
    }
    Ok(())
}

fn fraction(value: Option<f64>, field: &str) -> Result<(), String> {
    if let Some(v) = value {
        if !v.is_finite() || !(0.0..=1.0).contains(&v) {
            return Err(format!("{field} must be between 0 and 1"));
        }
    }
    Ok(())
}

/// Reject serde's positional-array representation for nested v2 objects.
pub(crate) fn check_objects(value: &serde_json::Value) -> Result<(), String> {
    fn object(v: &serde_json::Value, path: &str) -> Result<(), String> {
        if v.is_null() || v.is_object() {
            Ok(())
        } else {
            Err(format!("invalid JSON: {path} must be an object"))
        }
    }
    object(&value["profiles"], "profiles")?;
    if let Some(nodes) = value["nodes"].as_array() {
        for (i, node) in nodes.iter().enumerate() {
            object(&node["stock"], &format!("nodes[{i}].stock"))?;
        }
    }
    if let Some(items) = value["facilities"].as_array() {
        for (i, item) in items.iter().enumerate() {
            if !item.is_object() {
                return Err(format!("invalid JSON: facilities[{i}] must be an object"));
            }
        }
    }
    if let Some(flows) = value["flows"].as_array() {
        for (i, flow) in flows.iter().enumerate() {
            for key in ["codes", "radioactivity", "moisture", "evidence"] {
                object(&flow[key], &format!("flows[{i}].{key}"))?;
            }
            let hazard = &flow["hazard"];
            if !hazard.is_string() {
                object(hazard, &format!("flows[{i}].hazard"))?;
            }
            object(
                &hazard["national_codes"],
                &format!("flows[{i}].hazard.national_codes"),
            )?;
            if let Some(items) = flow["components"].as_array() {
                for (j, item) in items.iter().enumerate() {
                    if !item.is_object() {
                        return Err(format!(
                            "invalid JSON: flows[{i}].components[{j}] must be an object"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn validate(model: &Model) -> Result<(), String> {
    if model.schema_version == 1 {
        let has_v2 = model.facilities.is_some()
            || model.profiles.is_some()
            || model.evidence_registry.is_some()
            || model.fx_rates.is_some()
            || model.scenarios.is_some()
            || model
                .nodes
                .iter()
                .any(|n| n.kind.is_some() || n.stock.is_some())
            || model.flows.iter().any(|f| {
                f.class.is_some()
                    || f.hazard.is_some()
                    || f.codes.is_some()
                    || f.components.is_some()
                    || f.radioactivity.is_some()
                    || f.moisture.is_some()
                    || f.evidence.is_some()
                    || f.mass_basis.is_some()
                    || f.recycle.is_some()
            });
        return if has_v2 {
            Err("schema v2 fields require schema_version 2".into())
        } else {
            Ok(())
        };
    }

    for flow in &model.flows {
        let ctx = |field: &str| format!("flow {}: {field}", flow.id);
        let check = |result: Result<(), String>| result.map_err(|e| ctx(&e));
        if let Some(codes) = &flow.codes {
            check(text(&codes.ru_fkko, "codes.ru_fkko"))?;
            check(text(&codes.eu_low, "codes.eu_low"))?;
            check(text(&codes.cn_code, "codes.cn_code"))?;
        }
        if let Some(Hazard::Detailed(h)) = &flow.hazard {
            if let Some(c) = &h.national_codes {
                if let Some(ru) = &c.ru {
                    if !matches!(ru.as_str(), "I" | "II" | "III" | "IV" | "V") {
                        return Err(ctx("hazard.national_codes.ru must be I, II, III, IV or V"));
                    }
                }
                check(text(&c.eu, "hazard.national_codes.eu"))?;
                check(text(&c.cn, "hazard.national_codes.cn"))?;
                check(text(&c.us, "hazard.national_codes.us"))?;
            }
        }
        if let Some(components) = &flow.components {
            let mut seen = BTreeSet::new();
            let mut sum = 0.0;
            for c in components {
                if !ELEMENTS.split_whitespace().any(|e| e == c.element) {
                    return Err(ctx(&format!("unknown chemical element {:?}", c.element)));
                }
                if !seen.insert(c.element.as_str()) {
                    return Err(ctx(&format!("duplicate component {}", c.element)));
                }
                let name = format!("component {}", c.element);
                let check_comp_val = |value: Option<f64>, field: &str| -> Result<(), String> {
                    if let Some(v) = value {
                        let max = match c.unit {
                            ComponentUnit::MassFraction => 1.0,
                            ComponentUnit::Ppm => 1_000_000.0,
                        };
                        if !v.is_finite() || !(0.0..=max).contains(&v) {
                            return Err(format!("{field} must be between 0 and {max}"));
                        }
                    }
                    Ok(())
                };
                check(check_comp_val(c.fraction, &format!("{name} fraction")))?;
                check(check_comp_val(
                    c.detection_limit,
                    &format!("{name} detection_limit"),
                ))?;
                match c.status {
                    Some(ComponentStatus::BelowDetection) => {
                        if c.fraction.is_some() || c.detection_limit.is_none() {
                            return Err(ctx(&format!(
                                "{name}: below_detection requires detection_limit and no fraction"
                            )));
                        }
                    }
                    Some(ComponentStatus::Unknown) => {
                        if c.fraction.is_some() || c.detection_limit.is_some() {
                            return Err(ctx(&format!(
                                "{name}: unknown status cannot have a fraction or detection_limit"
                            )));
                        }
                    }
                    Some(ComponentStatus::Known) => {
                        if c.fraction.is_none() || c.detection_limit.is_some() {
                            return Err(ctx(&format!(
                                "{name}: known status requires a fraction and no detection_limit"
                            )));
                        }
                    }
                    None => {
                        if c.detection_limit.is_some() {
                            return Err(ctx(&format!(
                                "{name}: detection_limit requires below_detection status"
                            )));
                        }
                    }
                }
                if let Some(phase) = &c.phase {
                    crate::elements::lookup_phase_factor(&c.element, phase)
                        .map_err(|e| ctx(&format!("{name}: {e}")))?;
                } else if c.as_oxide == Some(true) {
                    return Err(ctx(&format!(
                        "{name}: as_oxide=true requires an explicit phase"
                    )));
                }
                if let Some(purity) = c.purity {
                    if !purity.is_finite() || purity <= 0.0 || purity > 1.0 {
                        return Err(ctx(&format!("{name}: purity must be in (0, 1]")));
                    }
                }
                let scale = match c.unit {
                    ComponentUnit::MassFraction => 1.0,
                    ComponentUnit::Ppm => 1e-6,
                };
                sum += c.fraction.unwrap_or(0.0) * scale;
            }
            if sum > 1.0 + 1e-12 {
                return Err(ctx("sum of known component fractions exceeds 1"));
            }
        }
        if let Some(r) = &flow.radioactivity {
            for (name, value) in [("u_bq_g", r.u_bq_g), ("th_bq_g", r.th_bq_g)] {
                if let Some(v) = value {
                    if !v.is_finite() || v < 0.0 {
                        return Err(ctx(&format!(
                            "radioactivity.{name} must be finite and nonnegative"
                        )));
                    }
                }
            }
        }
        if flow.recycle == Some(true) && (flow.from.is_none() || flow.to.is_none()) {
            return Err(ctx(
                "recycle flow must be an internal stream between two process nodes",
            ));
        }
        if let Some(m) = &flow.moisture {
            check(fraction(m.fraction, "moisture.fraction"))?;
            if let Some(mf) = m.fraction {
                if flow.mass_basis == Some(MassBasis::Dry) && mf >= 1.0 - 1e-12 {
                    return Err(ctx("100% moisture flow cannot use dry mass basis"));
                }
                if let Some(components) = &flow.components {
                    let wet_comp_sum: f64 = components
                        .iter()
                        .filter(|c| c.basis.unwrap_or(MassBasis::Wet) == MassBasis::Wet)
                        .filter_map(|c| {
                            let scale = match c.unit {
                                ComponentUnit::MassFraction => 1.0,
                                ComponentUnit::Ppm => 1e-6,
                            };
                            c.fraction.map(|f| f * scale)
                        })
                        .sum();
                    let has_positive_comp = components
                        .iter()
                        .filter_map(|c| c.fraction)
                        .any(|f| f > 0.0);
                    if mf >= 1.0 - 1e-12 && has_positive_comp {
                        return Err(ctx(
                            "100% moisture flow cannot contain positive dry component fraction",
                        ));
                    }
                    if mf + wet_comp_sum > 1.0 + 1e-12 {
                        return Err(ctx(
                            "moisture fraction plus known component fractions exceeds 1",
                        ));
                    }
                }
            }
        }
        if let Some(e) = &flow.evidence {
            check(text(&Some(e.source.clone()), "evidence.source"))?;
            check(text(&e.reference, "evidence.ref"))?;
        }
    }

    let mut nodes = BTreeMap::new();
    for node in &model.nodes {
        nodes.insert(node.id.as_str(), ());
        if let Some(st) = &node.stock {
            if model.basis.factor(&st.unit).is_none() {
                return Err(format!(
                    "node {}: unsupported stock unit {:?} for {:?}",
                    node.id, st.unit, model.basis
                ));
            }
            for (name, val, unc) in [
                ("opening", st.opening, st.opening_uncertainty),
                ("closing", st.closing, st.closing_uncertainty),
            ] {
                if !val.is_finite() || !unc.is_finite() || val < 0.0 || unc < 0.0 || unc > val {
                    return Err(format!(
                        "node {}: stock {name} and uncertainty must be finite, nonnegative, and uncertainty <= value",
                        node.id
                    ));
                }
            }
        }
    }
    if let Some(facilities) = &model.facilities {
        let mut seen = BTreeSet::new();
        for f in facilities {
            if !valid_id(&f.id) {
                return Err(format!("invalid facility id {:?}", f.id));
            }
            if !seen.insert(f.id.as_str()) {
                return Err(format!("duplicate facility {}", f.id));
            }
            text(
                &f.consequence_class,
                &format!("facility {} consequence_class", f.id),
            )?;
            if let Some(node) = &f.node {
                if !nodes.contains_key(node.as_str()) {
                    return Err(format!("facility {} refers to unknown node {node}", f.id));
                }
            }
        }
    }
    crate::evidence::validate_registry(model)?;
    if let Some(rates) = &model.fx_rates {
        let mut seen = BTreeSet::new();
        for r in rates {
            r.rub_per_unit()?;
            let code = r.currency.to_uppercase();
            if !seen.insert(code.clone()) {
                return Err(format!("duplicate fx_rate for currency {code}"));
            }
        }
    }
    if let Some(scenarios) = &model.scenarios {
        if !scenarios.is_empty() {
            crate::economics::compare_scenarios(scenarios)?;
        }
    }
    if let Some(p) = &model.profiles {
        let mut seen = BTreeSet::new();
        for j in &p.jurisdictions {
            if !seen.insert(("jurisdiction", j.as_str())) {
                return Err(format!("duplicate jurisdiction {}", j.as_str()));
            }
            crate::profiles::load(crate::profiles::ProfileKind::Jurisdiction, j.as_str())?;
        }
        for s in &p.sectors {
            if !seen.insert(("sector", s.as_str())) {
                return Err(format!("duplicate sector {}", s.as_str()));
            }
            crate::profiles::load(crate::profiles::ProfileKind::Sector, s.as_str())?;
        }
    }
    Ok(())
}

/// Convert a borrowed model to schema v2 without changing values or adding data.
pub fn convert_to_v2_ref(model: &Model) -> Result<Model, String> {
    let value = serde_json::to_value(model).map_err(|e| e.to_string())?;
    let copy = serde_json::from_value(value).map_err(|e| e.to_string())?;
    convert_to_v2(copy)
}

/// Convert a validated model to schema v2 without changing values or adding data.
pub fn convert_to_v2(mut model: Model) -> Result<Model, String> {
    let serialized = serde_json::to_value(&model).map_err(|e| e.to_string())?;
    let copy: Model = serde_json::from_value(serialized).map_err(|e| e.to_string())?;
    crate::audit(copy)?;
    model.schema_version = 2;
    Ok(model)
}

/// Physical consistency status across total mass and elemental balances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicalStatus {
    Pass,
    Fail,
    Possible,
    Incomplete,
}

impl PhysicalStatus {
    /// Canonical string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Possible => "possible",
            Self::Incomplete => "incomplete",
        }
    }
}

/// Data quality status based on evidence coverage and unknown compositions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DataQualityStatus {
    Complete,
    Partial,
    Incomplete,
}

impl DataQualityStatus {
    /// Canonical string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Incomplete => "incomplete",
        }
    }
}

/// Regulatory applicability axis (never a legal assessment or certificate).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RegulatoryStatus {
    Applicable,
    NotApplicable,
    Conflict,
    Unknown,
}

impl RegulatoryStatus {
    /// Canonical string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applicable => "applicable",
            Self::NotApplicable => "not_applicable",
            Self::Conflict => "conflict",
            Self::Unknown => "unknown",
        }
    }
}

/// Economics axis status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EconomicsStatus {
    Positive,
    Negative,
    Incomplete,
}

impl EconomicsStatus {
    /// Canonical string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
            Self::Incomplete => "incomplete",
        }
    }
}

/// Four independent audit verdict axes for schema v2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct VerdictAxes {
    pub physical_consistency: PhysicalStatus,
    pub data_quality: DataQualityStatus,
    pub regulatory_applicability: RegulatoryStatus,
    pub economics: EconomicsStatus,
    pub not_a_legal_assessment: bool,
}

/// Elemental balance for a single node or network boundary.
#[derive(Debug, Clone, Serialize)]
pub struct ElementScopeBalance {
    pub id: String,
    pub input: crate::Interval,
    pub output: crate::Interval,
    pub residual: crate::Interval,
    pub tolerance: f64,
    pub known_input_flows: usize,
    pub total_input_flows: usize,
    pub known_output_flows: usize,
    pub total_output_flows: usize,
    pub status: PhysicalStatus,
}

/// Independent mass balance for a single chemical element.
#[derive(Debug, Clone, Serialize)]
pub struct ElementBalance {
    pub element: String,
    pub status: PhysicalStatus,
    pub network: ElementScopeBalance,
    pub nodes: Vec<ElementScopeBalance>,
}

/// Explicit consistency or regulatory classification conflict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuditConflict {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_id: Option<String>,
    pub message: String,
}

/// Wet, dry, and water mass decomposition for a single flow.
#[derive(Debug, Clone, Serialize)]
pub struct FlowMassBreakdown {
    pub flow_id: String,
    pub mass_basis: MassBasis,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wet_mass: Option<crate::Interval>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dry_mass: Option<crate::Interval>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub water_mass: Option<crate::Interval>,
}

/// Stock change summary for a single node.
#[derive(Debug, Clone, Serialize)]
pub struct NodeStockSummary {
    pub node_id: String,
    pub opening: crate::Interval,
    pub closing: crate::Interval,
    /// closing - opening (positive = accumulation, negative = drawdown; never waste).
    pub net_change: crate::Interval,
}

/// Period inventory summary across all nodes with declared stocks.
#[derive(Debug, Clone, Serialize)]
pub struct StockSummary {
    pub opening_total: crate::Interval,
    pub closing_total: crate::Interval,
    pub net_change: crate::Interval,
    pub nodes: Vec<NodeStockSummary>,
}

/// Explicit internal recirculation summary separated from external boundary flows.
#[derive(Debug, Clone, Serialize)]
pub struct RecycleSummary {
    pub recycle_flow_ids: Vec<String>,
    pub internal_recycle_total: crate::Interval,
    pub external_input_total: crate::Interval,
    pub external_output_total: crate::Interval,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_turnover_ratio: Option<f64>,
}

/// Structured v2 audit summary attached to schema v2 reports.
#[derive(Debug, Clone, Serialize)]
pub struct V2Audit {
    pub axes: VerdictAxes,
    pub confirmed_mass_share: f64,
    pub elemental_balances: Vec<ElementBalance>,
    pub conflicts: Vec<AuditConflict>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flow_mass_breakdown: Vec<FlowMassBreakdown>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock_summary: Option<StockSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recycle_summary: Option<RecycleSummary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub composition_feasibility: Vec<crate::elements::FlowCompositionFeasibility>,
    pub manifest: crate::evidence::AuditManifest,
    pub evidence_coverage: crate::evidence::EvidenceCoverage,
    pub lineage: Vec<crate::evidence::LineageEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fx_rates: Vec<crate::economics::FxRate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario_comparison: Option<crate::economics::ScenarioComparison>,
}

#[derive(Default)]
struct ElemAccum {
    input: crate::Interval,
    output: crate::Interval,
    has_unknown_input: bool,
    has_unknown_output: bool,
    known_input_flows: usize,
    total_input_flows: usize,
    known_output_flows: usize,
    total_output_flows: usize,
}

enum ElemContribution {
    Known(crate::Interval),
    Unknown,
}

fn scale_interval(iv: crate::Interval, factor: f64) -> Result<crate::Interval, String> {
    let out = crate::Interval {
        nominal: iv.nominal * factor,
        lower: iv.lower * factor,
        upper: iv.upper * factor,
    };
    if !out.nominal.is_finite() || !out.lower.is_finite() || !out.upper.is_finite() {
        Err("arithmetic overflow in mass decomposition".into())
    } else {
        Ok(out)
    }
}

fn decompose_flow_mass(
    flow: &crate::Flow,
    canonical: crate::Interval,
) -> Result<FlowMassBreakdown, String> {
    let mass_basis = flow.mass_basis.unwrap_or(MassBasis::Wet);
    let mf = flow.moisture.as_ref().and_then(|m| m.fraction);
    let (wet_mass, dry_mass, water_mass) = match mass_basis {
        MassBasis::Wet => {
            if let Some(m) = mf {
                let dry = scale_interval(canonical, 1.0 - m)?;
                let water = scale_interval(canonical, m)?;
                (Some(canonical), Some(dry), Some(water))
            } else {
                (Some(canonical), None, None)
            }
        }
        MassBasis::Dry => {
            if let Some(m) = mf {
                let inv = 1.0 / (1.0 - m);
                let wet = scale_interval(canonical, inv)?;
                let water = scale_interval(wet, m)?;
                (Some(wet), Some(canonical), Some(water))
            } else {
                (None, Some(canonical), None)
            }
        }
    };
    Ok(FlowMassBreakdown {
        flow_id: flow.id.clone(),
        mass_basis,
        wet_mass,
        dry_mass,
        water_mass,
    })
}

fn element_contribution(
    flow: &crate::Flow,
    decomp: &FlowMassBreakdown,
    element: &str,
) -> Result<ElemContribution, String> {
    let Some(components) = &flow.components else {
        return Ok(ElemContribution::Unknown);
    };
    let Some(comp) = components.iter().find(|c| c.element == element) else {
        return Ok(ElemContribution::Unknown);
    };
    let comp_basis = comp.basis.unwrap_or(MassBasis::Wet);
    let base_mass = match comp_basis {
        MassBasis::Wet => decomp.wet_mass,
        MassBasis::Dry => decomp.dry_mass,
    };
    let Some(base) = base_mass else {
        // Unknown moisture makes wet<->dry conversion undefined.
        return Ok(ElemContribution::Unknown);
    };
    let raw_unit_scale = match comp.unit {
        ComponentUnit::MassFraction => 1.0,
        ComponentUnit::Ppm => 1e-6,
    };
    let oxide_div = if comp.as_oxide == Some(true) {
        let phase = comp.phase.as_deref().unwrap_or("elemental");
        crate::elements::lookup_phase_factor(&comp.element, phase)?
    } else {
        1.0
    };
    let unit_scale = raw_unit_scale / oxide_div;
    match comp.status {
        Some(ComponentStatus::BelowDetection) => {
            let lod = comp.detection_limit.unwrap_or(0.0) * unit_scale;
            let upper = base.upper * lod;
            if !upper.is_finite() {
                return Err("arithmetic overflow in elemental balance".into());
            }
            Ok(ElemContribution::Known(crate::Interval {
                nominal: 0.0,
                lower: 0.0,
                upper,
            }))
        }
        Some(ComponentStatus::Unknown) => Ok(ElemContribution::Unknown),
        Some(ComponentStatus::Known) | None => {
            let Some(f) = comp.fraction else {
                return Ok(ElemContribution::Unknown);
            };
            let interval = scale_interval(base, f * unit_scale)?;
            Ok(ElemContribution::Known(interval))
        }
    }
}

fn finalize_elem_scope(
    id: String,
    acc: ElemAccum,
    relative_tolerance: f64,
) -> Result<ElementScopeBalance, String> {
    let residual = crate::Interval {
        nominal: acc.input.nominal - acc.output.nominal,
        lower: acc.input.lower - acc.output.upper,
        upper: acc.input.upper - acc.output.lower,
    };
    if !residual.nominal.is_finite() || !residual.lower.is_finite() || !residual.upper.is_finite() {
        return Err("arithmetic overflow in elemental residual".into());
    }
    let scale = acc.input.nominal.max(acc.output.nominal);
    let tol = if relative_tolerance > 0.0 {
        (relative_tolerance * scale).max(1e-12 * scale.max(1.0))
    } else {
        1e-12 * scale.max(1.0)
    };
    let status = if !acc.has_unknown_input && residual.upper < -tol {
        // Known output strictly exceeds maximum possible input — physically impossible.
        PhysicalStatus::Fail
    } else if acc.has_unknown_input || acc.has_unknown_output {
        PhysicalStatus::Incomplete
    } else if residual.lower >= -tol && residual.upper <= tol {
        PhysicalStatus::Pass
    } else if residual.lower > tol || residual.upper < -tol {
        PhysicalStatus::Fail
    } else {
        PhysicalStatus::Possible
    };
    Ok(ElementScopeBalance {
        id,
        input: acc.input,
        output: acc.output,
        residual,
        tolerance: tol,
        known_input_flows: acc.known_input_flows,
        total_input_flows: acc.total_input_flows,
        known_output_flows: acc.known_output_flows,
        total_output_flows: acc.total_output_flows,
        status,
    })
}

fn combine_physical(statuses: impl IntoIterator<Item = PhysicalStatus>) -> PhysicalStatus {
    let mut has_incomplete = false;
    let mut has_possible = false;
    for s in statuses {
        match s {
            PhysicalStatus::Fail => return PhysicalStatus::Fail,
            PhysicalStatus::Incomplete => has_incomplete = true,
            PhysicalStatus::Possible => has_possible = true,
            PhysicalStatus::Pass => {}
        }
    }
    if has_incomplete {
        PhysicalStatus::Incomplete
    } else if has_possible {
        PhysicalStatus::Possible
    } else {
        PhysicalStatus::Pass
    }
}

pub(crate) fn evaluate(
    model: &Model,
    canonical_flows: &BTreeMap<String, crate::Interval>,
    node_stocks: &BTreeMap<String, (crate::Interval, crate::Interval)>,
    external_input: crate::Interval,
    external_output: crate::Interval,
    order: &[String],
    mass_overall: crate::Verdict,
) -> Result<V2Audit, String> {
    // 0. Decompose wet/dry/water mass per flow.
    let mut breakdowns: BTreeMap<String, FlowMassBreakdown> = BTreeMap::new();
    let mut has_any_moisture_or_basis = false;
    for flow in &model.flows {
        let canonical = canonical_flows[&flow.id];
        if flow.moisture.is_some() || flow.mass_basis.is_some() {
            has_any_moisture_or_basis = true;
        }
        breakdowns.insert(flow.id.clone(), decompose_flow_mass(flow, canonical)?);
    }
    // 1. Collect all chemical elements mentioned across flows and node stocks.
    let mut elements = BTreeSet::new();
    let mut has_any_unknown_component = false;
    for flow in &model.flows {
        if let Some(comps) = &flow.components {
            for c in comps {
                elements.insert(c.element.clone());
                if c.status == Some(ComponentStatus::Unknown)
                    || (c.status.is_none() && c.fraction.is_none())
                {
                    has_any_unknown_component = true;
                }
            }
        }
    }
    for node in &model.nodes {
        if let Some(stock) = &node.stock {
            if let Some(comps) = &stock.components {
                for c in comps {
                    elements.insert(c.element.clone());
                    if c.status == Some(ComponentStatus::Unknown)
                        || (c.status.is_none() && c.fraction.is_none())
                    {
                        has_any_unknown_component = true;
                    }
                }
            }
        }
    }

    // 2. Compute independent elemental balances.
    let mut elemental_balances = Vec::new();
    for element in &elements {
        let mut node_acc: BTreeMap<&str, ElemAccum> = order
            .iter()
            .map(|id| (id.as_str(), ElemAccum::default()))
            .collect();
        let mut net_acc = ElemAccum::default();

        for flow in &model.flows {
            let decomp = &breakdowns[&flow.id];
            let contrib = element_contribution(flow, decomp, element)?;
            let apply_in = |acc: &mut ElemAccum, c: &ElemContribution| -> Result<(), String> {
                acc.total_input_flows += 1;
                match c {
                    ElemContribution::Known(iv) => {
                        acc.input = crate::Interval {
                            nominal: acc.input.nominal + iv.nominal,
                            lower: acc.input.lower + iv.lower,
                            upper: acc.input.upper + iv.upper,
                        };
                        acc.known_input_flows += 1;
                    }
                    ElemContribution::Unknown => acc.has_unknown_input = true,
                }
                Ok(())
            };
            let apply_out = |acc: &mut ElemAccum, c: &ElemContribution| -> Result<(), String> {
                acc.total_output_flows += 1;
                match c {
                    ElemContribution::Known(iv) => {
                        acc.output = crate::Interval {
                            nominal: acc.output.nominal + iv.nominal,
                            lower: acc.output.lower + iv.lower,
                            upper: acc.output.upper + iv.upper,
                        };
                        acc.known_output_flows += 1;
                    }
                    ElemContribution::Unknown => acc.has_unknown_output = true,
                }
                Ok(())
            };

            match &flow.from {
                Some(src) => apply_out(node_acc.get_mut(src.as_str()).expect("node"), &contrib)?,
                None => apply_in(&mut net_acc, &contrib)?,
            }
            match &flow.to {
                Some(dst) => apply_in(node_acc.get_mut(dst.as_str()).expect("node"), &contrib)?,
                None => apply_out(&mut net_acc, &contrib)?,
            }
        }

        // Account for opening/closing node stocks in elemental balances (opening -> input, closing -> output).
        for node in &model.nodes {
            let Some((op, cl)) = node_stocks.get(&node.id) else {
                continue;
            };
            let stock_comps = node.stock.as_ref().and_then(|s| s.components.as_deref());
            let has_stock_change = (cl.nominal - op.nominal).abs() > 1e-12
                || (op.upper - op.lower).abs() > 1e-12
                || (cl.upper - cl.lower).abs() > 1e-12;
            let stock_elem_contrib = |base: crate::Interval| -> Result<ElemContribution, String> {
                let Some(comps) = stock_comps else {
                    return Ok(ElemContribution::Unknown);
                };
                let Some(comp) = comps.iter().find(|c| c.element == *element) else {
                    return Ok(ElemContribution::Unknown);
                };
                let raw_unit_scale = match comp.unit {
                    ComponentUnit::MassFraction => 1.0,
                    ComponentUnit::Ppm => 1e-6,
                };
                let oxide_div = if comp.as_oxide == Some(true) {
                    let phase = comp.phase.as_deref().unwrap_or("elemental");
                    crate::elements::lookup_phase_factor(&comp.element, phase)?
                } else {
                    1.0
                };
                let unit_scale = raw_unit_scale / oxide_div;
                match comp.status {
                    Some(ComponentStatus::BelowDetection) => {
                        let lod = comp.detection_limit.unwrap_or(0.0) * unit_scale;
                        let upper = base.upper * lod;
                        if !upper.is_finite() {
                            return Err("arithmetic overflow in stock elemental balance".into());
                        }
                        Ok(ElemContribution::Known(crate::Interval {
                            nominal: 0.0,
                            lower: 0.0,
                            upper,
                        }))
                    }
                    Some(ComponentStatus::Unknown) => Ok(ElemContribution::Unknown),
                    Some(ComponentStatus::Known) | None => {
                        let Some(f) = comp.fraction else {
                            return Ok(ElemContribution::Unknown);
                        };
                        Ok(ElemContribution::Known(scale_interval(
                            base,
                            f * unit_scale,
                        )?))
                    }
                }
            };
            let op_c = stock_elem_contrib(*op)?;
            let cl_c = stock_elem_contrib(*cl)?;
            let nacc = node_acc.get_mut(node.id.as_str()).expect("node");
            match (&op_c, &cl_c) {
                (ElemContribution::Known(oi), ElemContribution::Known(ci)) => {
                    for acc in [&mut *nacc, &mut net_acc] {
                        acc.input = crate::Interval {
                            nominal: acc.input.nominal + oi.nominal,
                            lower: acc.input.lower + oi.lower,
                            upper: acc.input.upper + oi.upper,
                        };
                        acc.output = crate::Interval {
                            nominal: acc.output.nominal + ci.nominal,
                            lower: acc.output.lower + ci.lower,
                            upper: acc.output.upper + ci.upper,
                        };
                    }
                }
                _ if has_stock_change => {
                    for acc in [&mut *nacc, &mut net_acc] {
                        acc.has_unknown_input = true;
                        acc.has_unknown_output = true;
                    }
                }
                _ => {}
            }
        }

        let mut nodes = Vec::with_capacity(order.len());
        for id in order {
            let acc = node_acc.remove(id.as_str()).expect("node");
            nodes.push(finalize_elem_scope(
                id.clone(),
                acc,
                model.relative_tolerance,
            )?);
        }
        let network = finalize_elem_scope("__network__".into(), net_acc, model.relative_tolerance)?;
        let status = combine_physical(nodes.iter().map(|n| n.status).chain([network.status]));
        elemental_balances.push(ElementBalance {
            element: element.clone(),
            status,
            network,
            nodes,
        });
    }

    // 3. Check hazard / regulatory consistency conflicts.
    let mut conflicts = Vec::new();
    for flow in &model.flows {
        let mut category = None;
        if let Some(hazard) = &flow.hazard {
            match hazard {
                Hazard::Category(c) => category = Some(*c),
                Hazard::Detailed(h) => {
                    category = Some(h.category);
                    if let Some(codes) = &h.national_codes {
                        if let Some(ru) = &codes.ru {
                            if h.category == HazardCategory::NonHazardous
                                && matches!(ru.as_str(), "I" | "II" | "III" | "IV")
                            {
                                conflicts.push(AuditConflict {
                                    code: "hazard_classification_conflict".into(),
                                    flow_id: Some(flow.id.clone()),
                                    message: format!(
                                        "flow {}: hazard category non_hazardous conflicts with RU hazard class {} (classes I-IV are hazardous)",
                                        flow.id, ru
                                    ),
                                });
                            }
                            if h.category == HazardCategory::Hazardous && ru == "V" {
                                conflicts.push(AuditConflict {
                                    code: "hazard_classification_conflict".into(),
                                    flow_id: Some(flow.id.clone()),
                                    message: format!(
                                        "flow {}: hazard category hazardous conflicts with RU hazard class V (class V is practically non-hazardous)",
                                        flow.id
                                    ),
                                });
                            }
                        }
                        if let Some(eu) = &codes.eu {
                            if h.category == HazardCategory::NonHazardous && eu.contains('*') {
                                conflicts.push(AuditConflict {
                                    code: "hazard_classification_conflict".into(),
                                    flow_id: Some(flow.id.clone()),
                                    message: format!(
                                        "flow {}: hazard category non_hazardous conflicts with hazardous EU LoW code {}",
                                        flow.id, eu
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
        if let Some(r) = &flow.radioactivity {
            if r.radioactive_waste == Some(true) && category == Some(HazardCategory::NonHazardous) {
                conflicts.push(AuditConflict {
                    code: "radioactivity_classification_conflict".into(),
                    flow_id: Some(flow.id.clone()),
                    message: format!(
                        "flow {}: radioactive_waste=true conflicts with hazard category non_hazardous",
                        flow.id
                    ),
                });
            }
        }
    }

    // 3b. Check stream composition physical feasibility (oxide/phase sum <= available mass).
    let mut composition_feasibility = Vec::new();
    let mut has_infeasible_composition = false;
    for flow in &model.flows {
        let Some(comps) = &flow.components else {
            continue;
        };
        let decomp = &breakdowns[&flow.id];
        let available_mass = match decomp.dry_mass.or(decomp.wet_mass) {
            Some(iv) => iv.nominal,
            None => continue,
        };
        let mut known_element_mass_sum = 0.0;
        let mut implied_phase_mass_sum = 0.0;
        let mut has_any_known = false;
        for c in comps {
            let Some(f) = c.fraction else { continue };
            let comp_basis = c.basis.unwrap_or(MassBasis::Wet);
            let base = match comp_basis {
                MassBasis::Wet => decomp.wet_mass,
                MassBasis::Dry => decomp.dry_mass,
            };
            let Some(base_iv) = base else { continue };
            has_any_known = true;
            let raw_scale = match c.unit {
                ComponentUnit::MassFraction => 1.0,
                ComponentUnit::Ppm => 1e-6,
            };
            let factor = if let Some(phase) = &c.phase {
                crate::elements::lookup_phase_factor(&c.element, phase)?
            } else {
                1.0
            };
            let (elem_mass, phase_mass) = if c.as_oxide == Some(true) {
                let pm = base_iv.nominal * f * raw_scale;
                (pm / factor, pm)
            } else {
                let em = base_iv.nominal * f * raw_scale;
                (em, em * factor)
            };
            known_element_mass_sum += elem_mass;
            implied_phase_mass_sum += phase_mass;
        }
        if has_any_known {
            let remaining_mass = available_mass - implied_phase_mass_sum;
            let eps = 1e-6 * available_mass.max(1.0);
            let feasible = remaining_mass >= -eps;
            if !feasible {
                has_infeasible_composition = true;
                conflicts.push(AuditConflict {
                    code: "composition_infeasible_negative_remaining_mass".into(),
                    flow_id: Some(flow.id.clone()),
                    message: format!(
                        "flow {}: implied phase/oxide mass ({:.2}) exceeds available mass ({:.2}); remaining mass is {:.2}",
                        flow.id, implied_phase_mass_sum, available_mass, remaining_mass
                    ),
                });
            }
            composition_feasibility.push(crate::elements::FlowCompositionFeasibility {
                flow_id: flow.id.clone(),
                available_mass,
                known_element_mass_sum,
                implied_phase_mass_sum,
                remaining_mass,
                feasible,
            });
        }
    }

    // 4. Compute four independent axes.
    let mass_status = match mass_overall {
        crate::Verdict::Balanced => PhysicalStatus::Pass,
        crate::Verdict::PossibleBalance => PhysicalStatus::Possible,
        crate::Verdict::Unbalanced => PhysicalStatus::Fail,
    };
    let feasibility_status = if has_infeasible_composition {
        PhysicalStatus::Fail
    } else {
        PhysicalStatus::Pass
    };
    let physical_consistency = combine_physical(
        [mass_status, feasibility_status]
            .into_iter()
            .chain(elemental_balances.iter().map(|e| e.status)),
    );

    let registry_map: BTreeMap<&str, &crate::evidence::EvidenceRecord> = model
        .evidence_registry
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|r| (r.id.as_str(), r))
        .collect();
    let mut total_mass = 0.0;
    let mut confirmed_mass = 0.0;
    let mut documented_flows = 0usize;
    let mut confirmed_flows = 0usize;
    for flow in &model.flows {
        let m = canonical_flows[&flow.id].nominal;
        total_mass += m;
        if let Some(ev) = &flow.evidence {
            documented_flows += 1;
            let status = ev
                .status
                .or_else(|| {
                    ev.id
                        .as_deref()
                        .and_then(|id| registry_map.get(id))
                        .and_then(|r| r.status)
                })
                .unwrap_or(crate::evidence::DataStatus::Unknown);
            if status.is_confirmed() {
                confirmed_mass += m;
                confirmed_flows += 1;
            }
        }
    }
    let confirmed_mass_share = if total_mass > 0.0 {
        confirmed_mass / total_mass
    } else {
        0.0
    };
    let data_quality = if documented_flows == 0 {
        DataQualityStatus::Incomplete
    } else if confirmed_flows == model.flows.len()
        && !model.flows.is_empty()
        && !has_any_unknown_component
    {
        DataQualityStatus::Complete
    } else {
        DataQualityStatus::Partial
    };

    let has_regulatory_conflict = conflicts.iter().any(|c| {
        c.code == "hazard_classification_conflict"
            || c.code == "radioactivity_classification_conflict"
    });
    let regulatory_applicability = if has_regulatory_conflict {
        RegulatoryStatus::Conflict
    } else if let Some(p) = &model.profiles {
        let has_specific =
            p.jurisdictions.iter().any(|j| *j != Jurisdiction::Generic) || !p.sectors.is_empty();
        if has_specific {
            RegulatoryStatus::Applicable
        } else {
            RegulatoryStatus::NotApplicable
        }
    } else {
        RegulatoryStatus::Unknown
    };

    // 5. Stock summary (if any node declares opening/closing stock).
    let stock_summary = if !node_stocks.is_empty() {
        let mut opening_total = crate::Interval::default();
        let mut closing_total = crate::Interval::default();
        let mut stock_nodes = Vec::new();
        for (node_id, (op, cl)) in node_stocks {
            opening_total = crate::Interval {
                nominal: opening_total.nominal + op.nominal,
                lower: opening_total.lower + op.lower,
                upper: opening_total.upper + op.upper,
            };
            closing_total = crate::Interval {
                nominal: closing_total.nominal + cl.nominal,
                lower: closing_total.lower + cl.lower,
                upper: closing_total.upper + cl.upper,
            };
            let net_change = crate::Interval {
                nominal: cl.nominal - op.nominal,
                lower: cl.lower - op.upper,
                upper: cl.upper - op.lower,
            };
            stock_nodes.push(NodeStockSummary {
                node_id: node_id.clone(),
                opening: *op,
                closing: *cl,
                net_change,
            });
        }
        let net_change = crate::Interval {
            nominal: closing_total.nominal - opening_total.nominal,
            lower: closing_total.lower - opening_total.upper,
            upper: closing_total.upper - opening_total.lower,
        };
        Some(StockSummary {
            opening_total,
            closing_total,
            net_change,
            nodes: stock_nodes,
        })
    } else {
        None
    };

    // 6. Explicit internal recirculation summary.
    let mut recycle_flow_ids = Vec::new();
    let mut internal_recycle_total = crate::Interval::default();
    for flow in &model.flows {
        if flow.recycle == Some(true) {
            let iv = canonical_flows[&flow.id];
            recycle_flow_ids.push(flow.id.clone());
            internal_recycle_total = crate::Interval {
                nominal: internal_recycle_total.nominal + iv.nominal,
                lower: internal_recycle_total.lower + iv.lower,
                upper: internal_recycle_total.upper + iv.upper,
            };
        }
    }
    let recycle_summary = if !recycle_flow_ids.is_empty() {
        let internal_turnover_ratio = if external_input.nominal > 0.0 {
            Some(internal_recycle_total.nominal / external_input.nominal)
        } else {
            None
        };
        Some(RecycleSummary {
            recycle_flow_ids,
            internal_recycle_total,
            external_input_total: external_input,
            external_output_total: external_output,
            internal_turnover_ratio,
        })
    } else {
        None
    };

    let flow_mass_breakdown = if has_any_moisture_or_basis {
        breakdowns.into_values().collect()
    } else {
        Vec::new()
    };

    let (manifest, evidence_coverage, lineage) =
        crate::evidence::compute_coverage_and_lineage(model, canonical_flows, order)?;

    let fx_rates = model.fx_rates.clone().unwrap_or_default();
    let scenario_comparison = match &model.scenarios {
        Some(sc) if !sc.is_empty() => Some(crate::economics::compare_scenarios(sc)?),
        _ => None,
    };
    let economics_axis = match &scenario_comparison {
        Some(cmp) => {
            let contribs: Vec<i128> = cmp
                .scenarios
                .iter()
                .filter_map(|s| s.contribution.map(|m| m.micro))
                .collect();
            if contribs.len() == cmp.scenarios.len() && !contribs.is_empty() {
                if contribs.iter().any(|&c| c > 0) {
                    EconomicsStatus::Positive
                } else {
                    EconomicsStatus::Negative
                }
            } else {
                EconomicsStatus::Incomplete
            }
        }
        None => EconomicsStatus::Incomplete,
    };

    Ok(V2Audit {
        axes: VerdictAxes {
            physical_consistency,
            data_quality,
            regulatory_applicability,
            economics: economics_axis,
            not_a_legal_assessment: true,
        },
        confirmed_mass_share,
        elemental_balances,
        conflicts,
        flow_mass_breakdown,
        stock_summary,
        recycle_summary,
        composition_feasibility,
        manifest,
        evidence_coverage,
        lineage,
        fx_rates,
        scenario_comparison,
    })
}
