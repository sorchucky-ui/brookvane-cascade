//! Evidence registry, data provenance, calculation lineage, and structured descendant diffs.

use crate::{valid_id, Model, Report};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Provenance status of a quantitative input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DataStatus {
    Measured,
    Derived,
    Assumed,
    Literature,
    Contract,
    Unknown,
}

impl DataStatus {
    /// Canonical string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Derived => "derived",
            Self::Assumed => "assumed",
            Self::Literature => "literature",
            Self::Contract => "contract",
            Self::Unknown => "unknown",
        }
    }

    /// True when the datum is backed by primary measurement or signed contract.
    pub fn is_confirmed(self) -> bool {
        matches!(self, Self::Measured | Self::Contract)
    }
}

/// Centralized evidence record referenced by flows and components.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRecord {
    pub id: String,
    pub source: String,
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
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
    pub status: Option<DataStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncertainty_note: Option<String>,
}

/// Per-denominator evidence coverage without double-counting internal streams.
#[derive(Debug, Clone, Serialize)]
pub struct EvidenceCoverage {
    /// Confirmed (evidence-backed) share of external input mass.
    pub external_input_confirmed_share: f64,
    /// Confirmed (evidence-backed) share of external output mass.
    pub external_output_confirmed_share: f64,
    /// Confirmed (`measured` or `contract`) share across all flows.
    pub all_flows_confirmed_share: f64,
    /// Share of all flows that have any evidence metadata attached (including `assumed`/`derived`).
    pub documented_flows_share: f64,
    /// Share of external input mass backed specifically by `measured` or `contract` status.
    pub external_input_measured_share: f64,
    /// External input mass grouped by DataStatus (no double counting of internal flows).
    pub external_input_by_status: BTreeMap<String, f64>,
    /// Flow IDs lacking any evidence record.
    pub unverified_flow_ids: Vec<String>,
}

/// Explicit calculation lineage entry for a node, network, or elemental balance.
#[derive(Debug, Clone, Serialize)]
pub struct LineageEntry {
    pub target_id: String,
    pub target_kind: String,
    pub formula: String,
    pub flow_ids: Vec<String>,
    pub evidence_ids: Vec<String>,
}

/// Reproducible calculation manifest with input hash and version metadata.
#[derive(Debug, Clone, Serialize)]
pub struct AuditManifest {
    pub cascade_version: String,
    pub schema_version: u32,
    pub model_sha256: String,
    pub evidence_record_count: usize,
}

/// Structured diff of a single numeric metric between two audit reports.
#[derive(Debug, Clone, Serialize)]
pub struct MetricDelta {
    pub target_id: String,
    pub before_nominal: f64,
    pub after_nominal: f64,
    pub delta: f64,
    pub before_verdict: String,
    pub after_verdict: String,
}

/// Structured descendant diff produced when one or more measurements change.
#[derive(Debug, Clone, Serialize)]
pub struct ReportDiff {
    pub changed_flows: Vec<MetricDelta>,
    pub affected_nodes: Vec<MetricDelta>,
    pub network_delta: Option<MetricDelta>,
    pub affected_elements: Vec<MetricDelta>,
    pub overall_changed: bool,
}

fn valid_hex_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn valid_iso_date(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let Ok(y) = s[0..4].parse::<u32>() else {
        return false;
    };
    let Ok(m) = s[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(d) = s[8..10].parse::<u32>() else {
        return false;
    };
    if !(1..=12).contains(&m) || d == 0 {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
    let max_d = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    d <= max_d
}

fn check_opt_text(v: &Option<String>, field: &str) -> Result<(), String> {
    if let Some(s) = v {
        if s.trim().is_empty() || s.chars().any(char::is_control) {
            return Err(format!(
                "{field} must be a non-empty string without control characters"
            ));
        }
    }
    Ok(())
}

/// Validate the top-level evidence registry and flow evidence references.
pub(crate) fn validate_registry(model: &Model) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    if let Some(records) = &model.evidence_registry {
        for rec in records {
            if !valid_id(&rec.id) {
                return Err(format!("invalid evidence_registry id {:?}", rec.id));
            }
            if !ids.insert(rec.id.as_str()) {
                return Err(format!("duplicate evidence_registry id {}", rec.id));
            }
            check_opt_text(
                &Some(rec.source.clone()),
                &format!("evidence {} source", rec.id),
            )?;
            check_opt_text(&rec.reference, &format!("evidence {} ref", rec.id))?;
            check_opt_text(
                &rec.period_or_batch,
                &format!("evidence {} period_or_batch", rec.id),
            )?;
            check_opt_text(&rec.method, &format!("evidence {} method", rec.id))?;
            check_opt_text(
                &rec.lab_or_instrument,
                &format!("evidence {} lab_or_instrument", rec.id),
            )?;
            check_opt_text(
                &rec.uncertainty_note,
                &format!("evidence {} uncertainty_note", rec.id),
            )?;
            if let Some(date) = &rec.date {
                if !valid_iso_date(date) {
                    return Err(format!("evidence {}: invalid ISO date {:?}", rec.id, date));
                }
            }
            if let Some(h) = &rec.sha256 {
                if !valid_hex_sha256(h) {
                    return Err(format!(
                        "evidence {}: sha256 must be 64 hex characters",
                        rec.id
                    ));
                }
            }
        }
    }

    for flow in &model.flows {
        if let Some(ev) = &flow.evidence {
            if let Some(eid) = &ev.id {
                if !valid_id(eid) {
                    return Err(format!("flow {}: invalid evidence.id {:?}", flow.id, eid));
                }
                if !ids.is_empty() && !ids.contains(eid.as_str()) {
                    return Err(format!(
                        "flow {}: evidence.id {:?} not found in evidence_registry",
                        flow.id, eid
                    ));
                }
            }
            if let Some(date) = &ev.date {
                if !valid_iso_date(date) {
                    return Err(format!(
                        "flow {}: invalid evidence.date {:?}",
                        flow.id, date
                    ));
                }
            }
            if let Some(h) = &ev.sha256 {
                if !valid_hex_sha256(h) {
                    return Err(format!(
                        "flow {}: evidence.sha256 must be 64 hex characters",
                        flow.id
                    ));
                }
            }
            check_opt_text(
                &ev.period_or_batch,
                &format!("flow {} evidence.period_or_batch", flow.id),
            )?;
            check_opt_text(&ev.method, &format!("flow {} evidence.method", flow.id))?;
            check_opt_text(
                &ev.lab_or_instrument,
                &format!("flow {} evidence.lab_or_instrument", flow.id),
            )?;
        }
    }
    Ok(())
}

/// Compute per-denominator evidence coverage and calculation lineage.
pub(crate) fn compute_coverage_and_lineage(
    model: &Model,
    canonical_flows: &BTreeMap<String, crate::Interval>,
    order: &[String],
) -> Result<(AuditManifest, EvidenceCoverage, Vec<LineageEntry>), String> {
    let serialized = serde_json::to_vec(model).map_err(|e| e.to_string())?;
    let model_sha256 = crate::sha256::hex(&serialized);
    let registry_map: BTreeMap<&str, &EvidenceRecord> = model
        .evidence_registry
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|r| (r.id.as_str(), r))
        .collect();

    let mut ext_in_total = 0.0;
    let mut ext_in_confirmed = 0.0;
    let mut ext_in_measured = 0.0;
    let mut ext_out_total = 0.0;
    let mut ext_out_confirmed = 0.0;
    let mut all_total = 0.0;
    let mut all_confirmed = 0.0;
    let mut all_documented = 0.0;
    let mut by_status: BTreeMap<String, f64> = BTreeMap::new();
    let mut unverified_flow_ids = Vec::new();

    for flow in &model.flows {
        let m = canonical_flows[&flow.id].nominal;
        all_total += m;
        let has_ev = flow.evidence.is_some();
        let status = flow
            .evidence
            .as_ref()
            .and_then(|e| {
                e.status.or_else(|| {
                    e.id.as_deref()
                        .and_then(|id| registry_map.get(id))
                        .and_then(|r| r.status)
                })
            })
            .unwrap_or(DataStatus::Unknown);
        let is_confirmed = has_ev && status.is_confirmed();

        if has_ev {
            all_documented += m;
        }
        if is_confirmed {
            all_confirmed += m;
        } else {
            unverified_flow_ids.push(flow.id.clone());
        }
        if flow.from.is_none() {
            ext_in_total += m;
            if is_confirmed {
                ext_in_confirmed += m;
                ext_in_measured += m;
            }
            *by_status.entry(status.as_str().into()).or_insert(0.0) += m;
        }
        if flow.to.is_none() {
            ext_out_total += m;
            if is_confirmed {
                ext_out_confirmed += m;
            }
        }
    }

    let ratio = |num: f64, den: f64| if den > 0.0 { num / den } else { 0.0 };
    let coverage = EvidenceCoverage {
        external_input_confirmed_share: ratio(ext_in_confirmed, ext_in_total),
        external_output_confirmed_share: ratio(ext_out_confirmed, ext_out_total),
        all_flows_confirmed_share: ratio(all_confirmed, all_total),
        documented_flows_share: ratio(all_documented, all_total),
        external_input_measured_share: ratio(ext_in_measured, ext_in_total),
        external_input_by_status: by_status,
        unverified_flow_ids,
    };

    // Build calculation lineage for each node and network boundary.
    let mut lineage = Vec::new();
    for node_id in order {
        let mut flow_ids = Vec::new();
        let mut ev_ids = BTreeSet::new();
        for f in &model.flows {
            if f.from.as_deref() == Some(node_id.as_str())
                || f.to.as_deref() == Some(node_id.as_str())
            {
                flow_ids.push(f.id.clone());
                if let Some(ev) = &f.evidence {
                    ev_ids.insert(
                        ev.id
                            .clone()
                            .or_else(|| ev.reference.clone())
                            .unwrap_or_else(|| ev.source.clone()),
                    );
                }
            }
        }
        lineage.push(LineageEntry {
            target_id: node_id.clone(),
            target_kind: "node_balance".into(),
            formula: "residual = opening_stock + sum(inputs) - sum(outputs) - closing_stock".into(),
            flow_ids,
            evidence_ids: ev_ids.into_iter().collect(),
        });
    }

    let mut net_flows = Vec::new();
    let mut net_ev = BTreeSet::new();
    for f in &model.flows {
        if f.from.is_none() || f.to.is_none() {
            net_flows.push(f.id.clone());
            if let Some(ev) = &f.evidence {
                net_ev.insert(
                    ev.id
                        .clone()
                        .or_else(|| ev.reference.clone())
                        .unwrap_or_else(|| ev.source.clone()),
                );
            }
        }
    }
    lineage.push(LineageEntry {
        target_id: "__network__".into(),
        target_kind: "network_balance".into(),
        formula: "residual = sum(opening_stocks) + sum(external_inputs) - sum(external_outputs) - sum(closing_stocks)".into(),
        flow_ids: net_flows,
        evidence_ids: net_ev.into_iter().collect(),
    });

    let manifest = AuditManifest {
        cascade_version: env!("CARGO_PKG_VERSION").into(),
        schema_version: model.schema_version,
        model_sha256,
        evidence_record_count: registry_map.len(),
    };

    Ok((manifest, coverage, lineage))
}

/// Compute a structured diff of changed flows and all affected descendant balances between two reports.
pub fn diff_reports(before: &Report, after: &Report) -> ReportDiff {
    let eps = 1e-9;

    let before_flows: BTreeMap<&str, f64> = before
        .flows
        .iter()
        .map(|f| (f.id.as_str(), f.canonical.nominal))
        .collect();
    let mut changed_flows = Vec::new();
    for f in &after.flows {
        let b = before_flows.get(f.id.as_str()).copied().unwrap_or(0.0);
        let d = f.canonical.nominal - b;
        if d.abs() > eps {
            changed_flows.push(MetricDelta {
                target_id: f.id.clone(),
                before_nominal: b,
                after_nominal: f.canonical.nominal,
                delta: d,
                before_verdict: "flow".into(),
                after_verdict: "flow".into(),
            });
        }
    }

    let before_nodes: BTreeMap<&str, &crate::Balance> =
        before.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut affected_nodes = Vec::new();
    for n in &after.nodes {
        if let Some(bn) = before_nodes.get(n.id.as_str()) {
            let d = n.residual.nominal - bn.residual.nominal;
            if d.abs() > eps || n.verdict != bn.verdict {
                affected_nodes.push(MetricDelta {
                    target_id: n.id.clone(),
                    before_nominal: bn.residual.nominal,
                    after_nominal: n.residual.nominal,
                    delta: d,
                    before_verdict: bn.verdict.label().into(),
                    after_verdict: n.verdict.label().into(),
                });
            }
        }
    }

    let net_d = after.network.residual.nominal - before.network.residual.nominal;
    let network_delta = if net_d.abs() > eps || after.network.verdict != before.network.verdict {
        Some(MetricDelta {
            target_id: "__network__".into(),
            before_nominal: before.network.residual.nominal,
            after_nominal: after.network.residual.nominal,
            delta: net_d,
            before_verdict: before.network.verdict.label().into(),
            after_verdict: after.network.verdict.label().into(),
        })
    } else {
        None
    };

    let mut affected_elements = Vec::new();
    if let (Some(bv2), Some(av2)) = (&before.v2_audit, &after.v2_audit) {
        let b_map: BTreeMap<&str, &crate::v2::ElementBalance> = bv2
            .elemental_balances
            .iter()
            .map(|e| (e.element.as_str(), e))
            .collect();
        for ae in &av2.elemental_balances {
            if let Some(be) = b_map.get(ae.element.as_str()) {
                let d = ae.network.residual.nominal - be.network.residual.nominal;
                if d.abs() > eps || ae.status != be.status {
                    affected_elements.push(MetricDelta {
                        target_id: ae.element.clone(),
                        before_nominal: be.network.residual.nominal,
                        after_nominal: ae.network.residual.nominal,
                        delta: d,
                        before_verdict: be.status.as_str().into(),
                        after_verdict: ae.status.as_str().into(),
                    });
                }
            }
        }
    }

    ReportDiff {
        changed_flows,
        affected_nodes,
        network_delta,
        affected_elements,
        overall_changed: before.overall != after.overall,
    }
}
