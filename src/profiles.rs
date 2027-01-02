//! Embedded, versioned jurisdiction and sector profiles.

use crate::v2::FlowClass;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Shared disclaimer for profiles and reports.
pub const DISCLAIMER: &str = "Provena Cascade by Brookvane checks the consistency of the input data and does not provide a legal assessment of compliance. The calculation is not a recommendation of equipment or suppliers, is illustrative, and does not guarantee reduced payments or revenue. The company checks and submits final reports to the competent authorities.";

/// Kind of profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileKind {
    Jurisdiction,
    Sector,
}

/// Legal status at the profile snapshot date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RegulationStatus {
    InForce,
    AdoptedNotYetApplicable,
    Voluntary,
    Suspended,
    ReferenceOnly,
}

/// A dated requirement or application milestone.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Milestone {
    pub date: String,
    pub description: String,
}

/// State-level entry in a versioned catalog.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Subdivision {
    pub subdivision: String,
    pub id: String,
    pub citation: String,
    pub status: RegulationStatus,
    pub effective_date: Option<String>,
    pub source_url: String,
    pub summary: String,
}

/// A verified regulation or voluntary disclosure standard.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Regulation {
    pub id: String,
    pub title: String,
    pub citation: String,
    pub status: RegulationStatus,
    /// Null when the start date was not established by verification.
    pub effective_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    pub summary: String,
    pub source_url: String,
    pub additional_sources: Vec<String>,
    pub source_provenance: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_note: Option<String>,
    pub verified_on: String,
    pub indicators: Vec<String>,
    pub flow_classes: Vec<FlowClass>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub milestones: Vec<Milestone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subdivisions: Vec<Subdivision>,
}

/// Payment rate structure. Profiles never supply default payment values.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentRate {
    pub id: String,
    pub title: String,
    pub regulation: Option<String>,
    pub basis: String,
    pub currency: Option<String>,
    pub value: Option<f64>,
    pub source_url: Option<String>,
    pub source_date: Option<String>,
}

/// Draft, unverified item or future event with an unknown outcome.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PendingItem {
    pub id: String,
    pub title: String,
    pub date: Option<String>,
    pub status: String,
    pub source_url: Option<String>,
}

/// Data describing one jurisdiction or sector.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub profile_format: u32,
    pub id: String,
    pub kind: ProfileKind,
    pub name: String,
    pub version: String,
    pub as_of: String,
    pub disclaimer: String,
    pub flow_classes: Vec<FlowClass>,
    pub regulations: Vec<Regulation>,
    pub regulation_refs: Vec<String>,
    pub metrics: Vec<String>,
    pub payment_rates: Vec<PaymentRate>,
    pub pending_regulatory: Vec<PendingItem>,
}

/// Loaded profile together with the hash of its exact embedded bytes.
#[derive(Debug, Clone, Serialize)]
pub struct LoadedProfile {
    #[serde(flatten)]
    pub profile: Profile,
    pub hash_algorithm: &'static str,
    pub sha256: String,
}

macro_rules! embedded {
    ($kind:ident, $dir:literal, $id:literal) => {
        (
            ProfileKind::$kind,
            $id,
            include_str!(concat!("../profiles/", $dir, "/", $id, ".json")),
        )
    };
}

const EMBEDDED: &[(ProfileKind, &str, &str)] = &[
    embedded!(Jurisdiction, "jurisdictions", "ru"),
    embedded!(Jurisdiction, "jurisdictions", "cn"),
    embedded!(Jurisdiction, "jurisdictions", "eu"),
    embedded!(Jurisdiction, "jurisdictions", "us"),
    embedded!(Jurisdiction, "jurisdictions", "generic"),
    embedded!(Sector, "sectors", "mining"),
    embedded!(Sector, "sectors", "precious"),
    embedded!(Sector, "sectors", "ree"),
    embedded!(Sector, "sectors", "metals"),
    embedded!(Sector, "sectors", "batteries"),
    embedded!(Sector, "sectors", "ash-construction-plastics"),
];

fn url_ok(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    matches!(rest, Some(r) if !r.is_empty() && !r.starts_with('/'))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Validate a calendar date in YYYY-MM-DD form.
pub fn valid_date(date: &str) -> bool {
    let b = date.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let y: u32 = date[0..4].parse().unwrap_or(0);
    let m: u32 = date[5..7].parse().unwrap_or(0);
    let d: u32 = date[8..10].parse().unwrap_or(0);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y > 0 && d >= 1 && d <= days
}

fn date(value: &Option<String>, field: &str) -> Result<(), String> {
    match value {
        Some(v) if !valid_date(v) => Err(format!("invalid date for {field}: {v:?}")),
        _ => Ok(()),
    }
}

/// Parse and validate a single profile.
pub fn parse_profile(input: &str) -> Result<Profile, String> {
    let p: Profile = serde_json::from_str(input).map_err(|e| format!("invalid profile: {e}"))?;
    let err = |s: String| format!("invalid profile {}: {s}", p.id);
    if p.profile_format != 1 {
        return Err(err("unsupported profile_format".into()));
    }
    if p.id.trim().is_empty() || p.name.trim().is_empty() || p.version.trim().is_empty() {
        return Err(err("id, name and version are required".into()));
    }
    if !valid_date(&p.as_of) {
        return Err(err("invalid as_of date".into()));
    }
    if p.disclaimer.trim().is_empty() {
        return Err(err("disclaimer is required".into()));
    }
    let mut ids = BTreeSet::new();
    for r in &p.regulations {
        if r.id.trim().is_empty()
            || r.title.trim().is_empty()
            || r.citation.trim().is_empty()
            || r.indicators.is_empty()
        {
            return Err(err(format!(
                "regulation {:?} is missing required data",
                r.id
            )));
        }
        if !ids.insert(r.id.as_str()) {
            return Err(err(format!("duplicate regulation {}", r.id)));
        }
        if !url_ok(&r.source_url) || r.additional_sources.iter().any(|u| !url_ok(u)) {
            return Err(err(format!(
                "regulation {} requires a valid source URL",
                r.id
            )));
        }
        date(&r.effective_date, &r.id).map_err(err)?;
        date(&r.valid_until, &r.id).map_err(err)?;
        if !valid_date(&r.verified_on) {
            return Err(err(format!("invalid verified_on for {}", r.id)));
        }
        for m in &r.milestones {
            if !valid_date(&m.date) {
                return Err(err(format!("invalid milestone date for {}", r.id)));
            }
        }
        let mut sub = BTreeSet::new();
        for s in &r.subdivisions {
            if !sub.insert(s.id.as_str()) {
                return Err(err(format!("duplicate subdivision entry {}", s.id)));
            }
            if !url_ok(&s.source_url) {
                return Err(err(format!("{} requires a valid source URL", s.id)));
            }
            date(&s.effective_date, &s.id).map_err(err)?;
        }
    }
    let mut rates = BTreeSet::new();
    for r in &p.payment_rates {
        if !rates.insert(r.id.as_str()) {
            return Err(err(format!("duplicate payment rate {}", r.id)));
        }
        if r.value.is_some() {
            return Err(err(format!(
                "payment rate {} must not define a default value",
                r.id
            )));
        }
        if let Some(id) = &r.regulation {
            if !ids.contains(id.as_str()) {
                return Err(err(format!(
                    "payment rate {} refers to unknown regulation {id}",
                    r.id
                )));
            }
            if !r.source_url.as_deref().is_some_and(url_ok) {
                return Err(err(format!("payment rate {} requires a source URL", r.id)));
            }
        } else if r.source_url.as_deref().is_some_and(|u| !url_ok(u)) {
            return Err(err(format!(
                "payment rate {} has an invalid source URL",
                r.id
            )));
        }
        date(&r.source_date, &r.id).map_err(err)?;
    }
    for item in &p.pending_regulatory {
        if !ids.insert(item.id.as_str()) {
            return Err(err(format!("duplicate regulatory item {}", item.id)));
        }
        if item.title.trim().is_empty() || item.status.trim().is_empty() {
            return Err(err(format!("pending item {} is incomplete", item.id)));
        }
        date(&item.date, &item.id).map_err(err)?;
        if item.source_url.as_deref().is_some_and(|u| !url_ok(u)) {
            return Err(err(format!(
                "pending item {} has an invalid source URL",
                item.id
            )));
        }
    }
    Ok(p)
}

/// Load and validate every embedded profile and all cross-references.
pub fn load_all() -> Result<Vec<LoadedProfile>, String> {
    let mut all = Vec::new();
    for (kind, id, input) in EMBEDDED {
        let profile = parse_profile(input)?;
        if profile.kind != *kind || profile.id != *id {
            return Err(format!(
                "embedded profile {id} does not match its catalog entry"
            ));
        }
        all.push(LoadedProfile {
            profile,
            hash_algorithm: "SHA-256",
            sha256: crate::sha256::hex(input.as_bytes()),
        });
    }
    let mut catalog: BTreeMap<&str, ()> = BTreeMap::new();
    for p in &all {
        for r in &p.profile.regulations {
            if catalog.insert(r.id.as_str(), ()).is_some() {
                return Err(format!("duplicate regulation across profiles: {}", r.id));
            }
        }
    }
    for p in &all {
        let mut seen = BTreeSet::new();
        for id in &p.profile.regulation_refs {
            if !catalog.contains_key(id.as_str()) {
                return Err(format!(
                    "profile {} refers to unknown regulation {id}",
                    p.profile.id
                ));
            }
            if !seen.insert(id) {
                return Err(format!("profile {} repeats regulation {id}", p.profile.id));
            }
        }
    }
    drop(catalog);
    Ok(all)
}

/// Load one embedded profile by kind and identifier.
pub fn load(kind: ProfileKind, id: &str) -> Result<LoadedProfile, String> {
    let Some((_, _, input)) = EMBEDDED.iter().find(|(k, i, _)| *k == kind && *i == id) else {
        let (label, values) = match kind {
            ProfileKind::Jurisdiction => ("jurisdiction", crate::v2::Jurisdiction::VALUES),
            ProfileKind::Sector => ("sector", crate::v2::Sector::VALUES),
        };
        return Err(format!(
            "unknown {label} {id:?}; expected one of: {}",
            values.join(", ")
        ));
    };
    let profile = parse_profile(input)?;
    if profile.kind != kind || profile.id != id {
        return Err(format!(
            "embedded profile {id} does not match its catalog entry"
        ));
    }
    Ok(LoadedProfile {
        profile,
        hash_algorithm: "SHA-256",
        sha256: crate::sha256::hex(input.as_bytes()),
    })
}

/// A regulation selected from a profile.
#[derive(Debug, Clone, Serialize)]
pub struct SelectedRegulation {
    /// Profile that owns the regulation.
    pub profile: String,
    /// Whether the regulation is linked to a selected sector.
    pub sector_specific: bool,
    #[serde(flatten)]
    pub regulation: Regulation,
}

/// Identification and integrity data of a selected profile.
#[derive(Debug, Clone, Serialize)]
pub struct ProfileRef {
    pub id: String,
    pub kind: ProfileKind,
    pub name: String,
    pub version: String,
    pub as_of: String,
    pub hash_algorithm: &'static str,
    pub sha256: String,
}

/// Pending item associated with a selected profile.
#[derive(Debug, Clone, Serialize)]
pub struct SelectedPending {
    pub profile: String,
    #[serde(flatten)]
    pub item: PendingItem,
}

/// Result of selecting jurisdictions and sectors.
#[derive(Debug, Clone, Serialize)]
pub struct Selection {
    pub profiles: Vec<ProfileRef>,
    pub regulations: Vec<SelectedRegulation>,
    pub pending_regulatory: Vec<SelectedPending>,
    pub payment_rates: Vec<PaymentRate>,
    pub disclaimer: &'static str,
}

/// Resolve an explicit selection.
///
/// With jurisdictions only, all their regulations are listed. With sectors only,
/// all regulations linked to those sectors are listed. With both, each selected
/// jurisdiction's regulations linked to the selected sectors are listed together
/// with general reporting regulations of that jurisdiction; sector-owned
/// international standards are included as well. The shared international
/// voluntary standards (GRI 306, IFRS S1/S2) are listed for every jurisdiction
/// except `generic` and for every sector.
pub fn select(jurisdictions: &[String], sectors: &[String]) -> Result<Selection, String> {
    if jurisdictions.is_empty() && sectors.is_empty() {
        return Err("select at least one --jurisdiction or --sector".into());
    }
    // Validate names before loading the whole catalog.
    for j in jurisdictions {
        load(ProfileKind::Jurisdiction, j)?;
    }
    for s in sectors {
        load(ProfileKind::Sector, s)?;
    }
    let all = load_all()?;
    let selected_j: Vec<&LoadedProfile> = jurisdictions
        .iter()
        .filter_map(|id| {
            all.iter()
                .find(|p| p.profile.kind == ProfileKind::Jurisdiction && &p.profile.id == id)
        })
        .collect();
    let selected_s: Vec<&LoadedProfile> = sectors
        .iter()
        .filter_map(|id| {
            all.iter()
                .find(|p| p.profile.kind == ProfileKind::Sector && &p.profile.id == id)
        })
        .collect();

    let mut sector_ids = BTreeSet::new();
    for s in &selected_s {
        for r in &s.profile.regulations {
            sector_ids.insert(r.id.as_str());
        }
        for r in &s.profile.regulation_refs {
            sector_ids.insert(r.as_str());
        }
    }

    let mut result = Selection {
        profiles: Vec::new(),
        regulations: Vec::new(),
        pending_regulatory: Vec::new(),
        payment_rates: Vec::new(),
        disclaimer: DISCLAIMER,
    };
    for p in selected_j.iter().chain(&selected_s) {
        result.profiles.push(ProfileRef {
            id: p.profile.id.clone(),
            kind: p.profile.kind,
            name: p.profile.name.clone(),
            version: p.profile.version.clone(),
            as_of: p.profile.as_of.clone(),
            hash_algorithm: p.hash_algorithm,
            sha256: p.sha256.clone(),
        });
        for item in &p.profile.pending_regulatory {
            result.pending_regulatory.push(SelectedPending {
                profile: p.profile.id.clone(),
                item: item.clone(),
            });
        }
        result.payment_rates.extend(p.profile.payment_rates.clone());
    }

    let mut seen = BTreeSet::new();
    let mut push = |owner: &LoadedProfile, r: &Regulation| {
        if seen.insert(r.id.clone()) {
            result.regulations.push(SelectedRegulation {
                profile: owner.profile.id.clone(),
                sector_specific: sector_ids.contains(r.id.as_str()),
                regulation: r.clone(),
            });
        }
    };
    if !jurisdictions.is_empty() {
        for p in &selected_j {
            for r in &p.profile.regulations {
                if sectors.is_empty() || sector_ids.contains(r.id.as_str()) || is_general(&r.id) {
                    push(p, r);
                }
            }
        }
        for p in &selected_s {
            for r in &p.profile.regulations {
                push(p, r);
            }
        }
    } else {
        // Preserve sector reference order for sector-only queries.
        for s in &selected_s {
            for r in &s.profile.regulations {
                push(s, r);
            }
            for id in &s.profile.regulation_refs {
                for owner in &all {
                    if let Some(r) = owner.profile.regulations.iter().find(|r| &r.id == id) {
                        push(owner, r);
                    }
                }
            }
        }
    }
    // International voluntary standards shared by every jurisdiction and sector.
    let shared_layer = !selected_j.iter().any(|p| p.profile.id == "generic")
        && (!selected_j.is_empty() || !selected_s.is_empty());
    if shared_layer {
        for owner in &all {
            for r in &owner.profile.regulations {
                if SHARED_INTERNATIONAL_STANDARDS.contains(&r.id.as_str()) {
                    push(owner, r);
                }
            }
        }
    }
    Ok(result)
}

/// International voluntary standards listed for every jurisdiction except
/// `generic` and for every sector, whichever profile stores them.
const SHARED_INTERNATIONAL_STANDARDS: &[&str] = &["intl-gri-306", "intl-ifrs-s1-s2"];

/// Cross-industry reporting regulations remain listed when a sector is selected.
fn is_general(id: &str) -> bool {
    matches!(
        id,
        "ru-89-fz"
            | "ru-89-fz-17-1"
            | "ru-1589-r"
            | "ru-mnr-227"
            | "ru-waste-permits-2026"
            | "ru-2tp-614"
            | "ru-nvos-coefficients"
            | "ru-2409-r"
            | "ru-pp-2167"
            | "ru-pp-1621"
            | "ru-bank-714"
            | "ru-pp-1587"
            | "cn-ecological-code"
            | "cn-hj-1259"
            | "cn-environmental-disclosure"
            | "cn-environmental-protection-tax"
            | "cn-csds"
            | "cn-sse-sustainability"
            | "cn-szse-sustainability"
            | "cn-bse-sustainability"
            | "eu-csrd-2026-470"
            | "eu-csddd-2026-470"
            | "eu-vs-2026-1560"
            | "eu-esrs-2026-1563"
            | "eu-taxonomy-2026-73"
            | "eu-wsr-2024-1157"
            | "us-rcra-generator"
            | "us-emanifest"
            | "us-tri"
            | "us-tsca-pfas"
            | "us-sec-item103"
            | "us-ca-sb253-sb261"
    )
}

/// Human-readable profile listing.
pub fn selection_text(s: &Selection) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for p in &s.profiles {
        let kind = match p.kind {
            ProfileKind::Jurisdiction => "jurisdiction",
            ProfileKind::Sector => "sector",
        };
        writeln!(
            out,
            "Profile: {} ({kind}) | {} | version {} | as of {} | SHA-256 {}",
            p.id, p.name, p.version, p.as_of, p.sha256
        )
        .expect("write string");
    }
    writeln!(out, "Regulations: {}", s.regulations.len()).expect("write string");
    for item in &s.regulations {
        let r = &item.regulation;
        let status = match r.status {
            RegulationStatus::InForce => "in_force",
            RegulationStatus::AdoptedNotYetApplicable => "adopted_not_yet_applicable",
            RegulationStatus::Voluntary => "voluntary",
            RegulationStatus::Suspended => "suspended",
            RegulationStatus::ReferenceOnly => "reference_only",
        };
        writeln!(
            out,
            "- [{}] {} | {} | {} | effective: {}{}\n  {}\n  {}",
            item.profile,
            r.id,
            r.title,
            status,
            r.effective_date.as_deref().unwrap_or("not recorded"),
            if item.sector_specific {
                " | sector"
            } else {
                ""
            },
            r.citation,
            r.source_url
        )
        .expect("write string");
        if let Some(note) = &r.source_note {
            writeln!(out, "  Source note: {note}").expect("write string");
        }
    }
    if !s.pending_regulatory.is_empty() {
        out.push_str("Watch list (not applied as current regulations):\n");
        for p in &s.pending_regulatory {
            writeln!(
                out,
                "- [{}] {} | {} | {}",
                p.profile,
                p.item.date.as_deref().unwrap_or("date unknown"),
                p.item.status,
                p.item.title
            )
            .expect("write string");
        }
    }
    writeln!(out, "{}", s.disclaimer).expect("write string");
    out
}
