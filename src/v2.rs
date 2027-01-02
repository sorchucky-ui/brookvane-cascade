//! Optional schema v2 metadata. Metadata never changes the mass balance.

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
    /// Unit of an element fraction.
    ComponentUnit { MassFraction => "mass_fraction" }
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
    /// Mass fraction in [0, 1]. Missing or null means unknown, never zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraction: Option<f64>,
    pub unit: ComponentUnit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ComponentStatus>,
    /// Upper mass-fraction bound for a below-detection measurement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detection_limit: Option<f64>,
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
            || model.nodes.iter().any(|n| n.kind.is_some())
            || model.flows.iter().any(|f| {
                f.class.is_some()
                    || f.hazard.is_some()
                    || f.codes.is_some()
                    || f.components.is_some()
                    || f.radioactivity.is_some()
                    || f.moisture.is_some()
                    || f.evidence.is_some()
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
                check(fraction(c.fraction, &format!("{name} fraction")))?;
                check(fraction(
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
                sum += c.fraction.unwrap_or(0.0);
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
        if let Some(m) = &flow.moisture {
            check(fraction(m.fraction, "moisture.fraction"))?;
        }
        if let Some(e) = &flow.evidence {
            check(text(&Some(e.source.clone()), "evidence.source"))?;
            check(text(&e.reference, "evidence.ref"))?;
        }
    }

    let mut nodes = BTreeMap::new();
    for node in &model.nodes {
        nodes.insert(node.id.as_str(), ());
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
