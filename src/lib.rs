//! Deterministic, static material-flow accounting. No process simulation.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub mod economics;
pub mod elements;
pub mod evidence;
pub mod executive_ui;
mod formats;
pub mod profiles;
pub mod sha256;
pub mod v2;
pub use executive_ui::report_executive_html;
pub use formats::{
    parse_csv, report_dot, report_economics_csv, report_flows_csv, report_mermaid,
    sanitize_csv_cell, MODEL_SCHEMA, MODEL_SCHEMA_V1, MODEL_SCHEMA_V2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Mass,
    MassRate,
}
impl Basis {
    pub fn unit(self) -> &'static str {
        match self {
            Self::Mass => "kg",
            Self::MassRate => "kg/h",
        }
    }
    pub(crate) fn factor(self, unit: &str) -> Option<f64> {
        match (self, unit) {
            (Self::Mass, "g") | (Self::MassRate, "g/h") => Some(0.001),
            (Self::Mass, "kg") | (Self::MassRate, "kg/h") => Some(1.0),
            (Self::Mass, "t") | (Self::MassRate, "t/h") => Some(1000.0),
            (Self::MassRate, "kg/d") => Some(1.0 / 24.0),
            (Self::MassRate, "t/d") => Some(1000.0 / 24.0),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub schema_version: u32,
    pub basis: Basis,
    /// Absolute tolerance in canonical units (kg or kg/h).
    pub tolerance: f64,
    /// Additional tolerance as a fraction of the larger nominal input or
    /// output total of each balance. Default zero.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub relative_tolerance: f64,
    pub nodes: Vec<Node>,
    pub flows: Vec<Flow>,
    /// Optional facilities (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facilities: Option<Vec<v2::Facility>>,
    /// Optional explicit profile selection (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profiles: Option<v2::ProfileSelection>,
    /// Optional centralized evidence registry (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_registry: Option<Vec<evidence::EvidenceRecord>>,
    /// Optional official (CBR RF) or overridden FX rates for display conversion (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_rates: Option<Vec<economics::FxRate>>,
    /// Optional mutually exclusive economic scenarios in base currency RUB (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenarios: Option<Vec<economics::ScenarioInput>>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    /// Optional node kind (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<v2::NodeKind>,
    /// Optional opening/closing stock inventory (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<v2::Stock>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub id: String,
    /// null = external supply; target null = external destination.
    #[serde(deserialize_with = "required_nullable")]
    pub from: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub to: Option<String>,
    pub quantity: f64,
    pub unit: String,
    /// Symmetric deterministic bound in the same unit as quantity.
    #[serde(default)]
    pub uncertainty: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<v2::FlowClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hazard: Option<v2::Hazard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codes: Option<v2::Codes>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<v2::Component>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radioactivity: Option<v2::Radioactivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moisture: Option<v2::Moisture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<v2::Evidence>,
    /// Optional wet/dry mass basis for quantity (schema v2 only, default wet/as-is).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_basis: Option<v2::MassBasis>,
    /// Marks an explicit measured internal recirculation edge (schema v2 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recycle: Option<bool>,
}

fn required_nullable<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(d)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct Interval {
    pub nominal: f64,
    pub lower: f64,
    pub upper: f64,
}
impl Interval {
    fn new(quantity: f64, uncertainty: f64, factor: f64) -> Result<Self, String> {
        if !quantity.is_finite()
            || !uncertainty.is_finite()
            || quantity < 0.0
            || uncertainty < 0.0
            || uncertainty > quantity
        {
            return Err(
                "quantity and uncertainty must be finite and nonnegative; uncertainty <= quantity"
                    .into(),
            );
        }
        let lower = quantity - uncertainty;
        let x = Self {
            nominal: quantity * factor,
            lower: lower * factor,
            upper: (quantity + uncertainty) * factor,
        }
        .checked()?;
        let normalized_uncertainty = uncertainty * factor;
        if !normalized_uncertainty.is_finite() {
            return Err("arithmetic overflow: use smaller quantities".into());
        }
        for (name, original, normalized) in [
            ("quantity", quantity, x.nominal),
            ("uncertainty", uncertainty, normalized_uncertainty),
            ("lower bound", lower, x.lower),
        ] {
            if original > 0.0 && normalized == 0.0 {
                return Err(format!(
                    "underflow: positive {name} becomes zero in canonical units"
                ));
            }
        }
        Ok(x)
    }
    fn checked(self) -> Result<Self, String> {
        if !self.nominal.is_finite() || !self.lower.is_finite() || !self.upper.is_finite() {
            Err("arithmetic overflow: use smaller quantities".into())
        } else {
            Ok(self)
        }
    }
    fn add(self, b: Self) -> Result<Self, String> {
        Self {
            nominal: self.nominal + b.nominal,
            lower: self.lower + b.lower,
            upper: self.upper + b.upper,
        }
        .checked()
    }
    fn subtract(self, b: Self) -> Result<Self, String> {
        Self {
            nominal: self.nominal - b.nominal,
            lower: self.lower - b.upper,
            upper: self.upper - b.lower,
        }
        .checked()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Balanced,
    PossibleBalance,
    Unbalanced,
}
impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "balanced",
            Self::PossibleBalance => "possible_balance",
            Self::Unbalanced => "unbalanced",
        }
    }
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Balanced => 0,
            Self::PossibleBalance => 3,
            Self::Unbalanced => 1,
        }
    }
}
#[derive(Debug, Serialize)]
pub struct Balance {
    pub id: String,
    pub input: Interval,
    pub output: Interval,
    pub residual: Interval,
    pub verdict: Verdict,
    /// Effective tolerance; included only when relative tolerance is enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_tolerance: Option<f64>,
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

impl Balance {
    fn new(
        id: String,
        input: Interval,
        output: Interval,
        tolerance: f64,
        relative: f64,
    ) -> Result<Self, String> {
        let residual = input.subtract(output)?;
        let effective_tolerance = if relative > 0.0 {
            let value = tolerance + relative * input.nominal.max(output.nominal);
            if !value.is_finite() {
                return Err("arithmetic overflow: use smaller tolerances".into());
            }
            Some(value)
        } else {
            None
        };
        let tolerance = effective_tolerance.unwrap_or(tolerance);
        let verdict = if residual.lower >= -tolerance && residual.upper <= tolerance {
            Verdict::Balanced
        } else if residual.lower > tolerance || residual.upper < -tolerance {
            Verdict::Unbalanced
        } else {
            Verdict::PossibleBalance
        };
        Ok(Self {
            id,
            input,
            output,
            residual,
            verdict,
            effective_tolerance,
        })
    }
}
#[derive(Debug, Serialize)]
pub struct NormalizedFlow {
    pub id: String,
    #[serde(deserialize_with = "required_nullable")]
    pub from: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub to: Option<String>,
    pub original_quantity: f64,
    pub original_unit: String,
    pub original_uncertainty: f64,
    pub canonical: Interval,
}
#[derive(Debug, Serialize)]
pub struct Report {
    /// Version of the balance report format, which remains 1 for both input schemas.
    pub schema_version: u32,
    pub basis: Basis,
    pub canonical_unit: String,
    pub tolerance: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub relative_tolerance: f64,
    pub overall: Verdict,
    pub topological_order: Vec<String>,
    pub network: Balance,
    pub nodes: Vec<Balance>,
    pub flows: Vec<NormalizedFlow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v2_audit: Option<v2::V2Audit>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}
#[derive(Default)]
struct Totals {
    input: Interval,
    output: Interval,
    has_input: bool,
    has_output: bool,
}
// Preserve the original v1 parser, including its error messages.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyModel {
    schema_version: u32,
    basis: Basis,
    tolerance: f64,
    #[serde(default)]
    relative_tolerance: f64,
    nodes: Vec<LegacyNode>,
    flows: Vec<LegacyFlow>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyNode {
    id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyFlow {
    id: String,
    #[serde(deserialize_with = "required_nullable")]
    from: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    to: Option<String>,
    quantity: f64,
    unit: String,
    #[serde(default)]
    uncertainty: f64,
}

impl From<LegacyModel> for Model {
    fn from(m: LegacyModel) -> Self {
        Self {
            schema_version: m.schema_version,
            basis: m.basis,
            tolerance: m.tolerance,
            relative_tolerance: m.relative_tolerance,
            nodes: m
                .nodes
                .into_iter()
                .map(|n| Node {
                    id: n.id,
                    kind: None,
                    stock: None,
                })
                .collect(),
            flows: m
                .flows
                .into_iter()
                .map(|f| Flow {
                    id: f.id,
                    from: f.from,
                    to: f.to,
                    quantity: f.quantity,
                    unit: f.unit,
                    uncertainty: f.uncertainty,
                    class: None,
                    hazard: None,
                    codes: None,
                    components: None,
                    radioactivity: None,
                    moisture: None,
                    evidence: None,
                    mass_basis: None,
                    recycle: None,
                })
                .collect(),
            facilities: None,
            profiles: None,
            evidence_registry: None,
            fx_rates: None,
            scenarios: None,
        }
    }
}

/// Parse strict JSON. Unknown fields fail instead of being silently ignored.
/// Schema v1 and inputs with unsupported versions retain the original parser.
pub fn parse(input: &str) -> Result<Model, String> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let error = |e: serde_json::Error| format!("invalid JSON: {e}");
    let detected: Option<serde_json::Value> = serde_json::from_str(input).ok();
    let is_v2 = detected
        .as_ref()
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("schema_version"))
        .and_then(|v| v.as_u64())
        == Some(2);
    let model: Model = if is_v2 {
        serde_json::from_str(input).map_err(error)?
    } else {
        serde_json::from_str::<LegacyModel>(input)
            .map_err(error)?
            .into()
    };
    // Serde accepts positional arrays for structs; the schema requires objects.
    let value: serde_json::Value = serde_json::from_str(input).map_err(error)?;
    if !value.is_object() {
        return Err("invalid JSON: model must be an object".into());
    }
    for key in ["nodes", "flows"] {
        if let Some(items) = value.get(key).and_then(|v| v.as_array()) {
            for (i, item) in items.iter().enumerate() {
                if !item.is_object() {
                    return Err(format!("invalid JSON: {key}[{i}] must be an object"));
                }
            }
        }
    }
    if is_v2 {
        v2::check_objects(&value)?;
    }
    Ok(model)
}
/// Validate, normalize quantities, check a DAG, and audit all balances.
/// Shared internal flows are counted once at source and once at target, but not
/// added to external boundary totals. These are conservative interval bounds,
/// not statistical uncertainty or a feasibility solver.
pub fn audit(mut model: Model) -> Result<Report, String> {
    if model.schema_version != 1 && model.schema_version != 2 {
        return Err("only schema_version 1 or 2 is supported".into());
    }
    v2::validate(&model)?;
    if !model.tolerance.is_finite() || model.tolerance < 0.0 {
        return Err("tolerance must be finite and nonnegative".into());
    }
    if !model.relative_tolerance.is_finite() || model.relative_tolerance < 0.0 {
        return Err("relative tolerance must be finite and nonnegative".into());
    }
    if model.nodes.is_empty() || model.flows.is_empty() {
        return Err("nodes and flows must not be empty".into());
    }
    let mut totals: BTreeMap<String, Totals> = BTreeMap::new();
    let mut successors: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut node_stocks: BTreeMap<String, (Interval, Interval)> = BTreeMap::new();
    let mut total_opening_stock = Interval::default();
    let mut total_closing_stock = Interval::default();
    for node in &model.nodes {
        if !valid_id(&node.id) || node.id == "__network__" {
            return Err(format!("invalid/reserved node id {:?}", node.id));
        }
        let mut t = Totals::default();
        if let Some(st) = &node.stock {
            let factor = model.basis.factor(&st.unit).ok_or_else(|| {
                format!(
                    "node {}: unsupported stock unit {:?} for {:?}",
                    node.id, st.unit, model.basis
                )
            })?;
            let opening = Interval::new(st.opening, st.opening_uncertainty, factor)
                .map_err(|e| format!("node {} stock opening: {e}", node.id))?;
            let closing = Interval::new(st.closing, st.closing_uncertainty, factor)
                .map_err(|e| format!("node {} stock closing: {e}", node.id))?;
            t.input = t.input.add(opening)?;
            t.output = t.output.add(closing)?;
            t.has_input = true;
            t.has_output = true;
            total_opening_stock = total_opening_stock.add(opening)?;
            total_closing_stock = total_closing_stock.add(closing)?;
            node_stocks.insert(node.id.clone(), (opening, closing));
        }
        if totals.insert(node.id.clone(), t).is_some() {
            return Err(format!("duplicate node {}", node.id));
        }
        successors.insert(node.id.clone(), Vec::new());
        indegree.insert(node.id.clone(), 0);
    }
    let mut external_input = Interval::default();
    let mut external_output = Interval::default();
    let mut has_external_input = false;
    let mut has_external_output = false;
    let mut flow_ids = BTreeSet::new();
    let mut normalized = Vec::new();
    let mut canonical_flows: BTreeMap<String, Interval> = BTreeMap::new();
    model.flows.sort_by(|a, b| a.id.cmp(&b.id));
    for flow in &model.flows {
        if !valid_id(&flow.id) {
            return Err(format!("invalid flow id {:?}", flow.id));
        }
        if !flow_ids.insert(flow.id.clone()) {
            return Err(format!("duplicate flow {}", flow.id));
        }
        if flow.from.is_none() && flow.to.is_none() {
            return Err(format!("flow {} has no process endpoint", flow.id));
        }
        if flow.from.is_some() && flow.from == flow.to {
            return Err(format!("flow {} is a self-loop", flow.id));
        }
        let factor = model.basis.factor(&flow.unit).ok_or_else(|| {
            format!(
                "flow {}: unsupported unit {:?} for {:?}",
                flow.id, flow.unit, model.basis
            )
        })?;
        let amount = Interval::new(flow.quantity, flow.uncertainty, factor)
            .map_err(|e| format!("flow {}: {e}", flow.id))?;
        match &flow.from {
            Some(id) => {
                let t = totals
                    .get_mut(id)
                    .ok_or_else(|| format!("flow {}: unknown source node {id}", flow.id))?;
                t.output = t.output.add(amount)?;
                t.has_output = true;
            }
            None => {
                external_input = external_input.add(amount)?;
                has_external_input = true;
            }
        }
        match &flow.to {
            Some(id) => {
                let t = totals
                    .get_mut(id)
                    .ok_or_else(|| format!("flow {}: unknown target node {id}", flow.id))?;
                t.input = t.input.add(amount)?;
                t.has_input = true;
            }
            None => {
                external_output = external_output.add(amount)?;
                has_external_output = true;
            }
        }
        if let (Some(a), Some(b)) = (&flow.from, &flow.to) {
            if flow.recycle != Some(true) {
                successors.get_mut(a).expect("known node").push(b.clone());
                *indegree.get_mut(b).expect("known node") += 1;
            }
        }
        canonical_flows.insert(flow.id.clone(), amount);
        normalized.push(NormalizedFlow {
            id: flow.id.clone(),
            from: flow.from.clone(),
            to: flow.to.clone(),
            original_quantity: flow.quantity,
            original_unit: flow.unit.clone(),
            original_uncertainty: flow.uncertainty,
            canonical: amount,
        });
    }
    if !has_external_input || !has_external_output {
        return Err("network must have external input and output".into());
    }
    for (id, t) in &totals {
        if !t.has_input || !t.has_output {
            return Err(format!(
                "node {id} needs both an input and an output (include explicit residue streams)"
            ));
        }
    }
    let mut queue: VecDeque<String> = indegree
        .iter()
        .filter(|(_, n)| **n == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order = Vec::new();
    for values in successors.values_mut() {
        values.sort();
    }
    while let Some(id) = queue.pop_front() {
        order.push(id.clone());
        for next in &successors[&id] {
            let count = indegree.get_mut(next).expect("known node");
            *count -= 1;
            if *count == 0 {
                queue.push_back(next.clone());
            }
        }
    }
    if order.len() != totals.len() {
        let remaining: Vec<&str> = indegree
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(id, _)| id.as_str())
            .collect();
        let shown = remaining
            .iter()
            .take(10)
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        let more = if remaining.len() > 10 {
            format!(" and {} more", remaining.len() - 10)
        } else {
            String::new()
        };
        return Err(format!(
            "cycle detected: recycle loops require a different dynamic model; nodes in or downstream of cycles: {shown}{more}"
        ));
    }
    let mut nodes = Vec::new();
    for id in &order {
        let t = &totals[id];
        nodes.push(Balance::new(
            id.clone(),
            t.input,
            t.output,
            model.tolerance,
            model.relative_tolerance,
        )?);
    }
    // Boundary check uses external streams plus opening/closing inventory, so internal flows cancel.
    let network_in = external_input.add(total_opening_stock)?;
    let network_out = external_output.add(total_closing_stock)?;
    let network = Balance::new(
        "__network__".into(),
        network_in,
        network_out,
        model.tolerance,
        model.relative_tolerance,
    )?;
    let mass_overall = nodes
        .iter()
        .map(|n| n.verdict)
        .chain([network.verdict])
        .max()
        .expect("nonempty");
    let v2_audit = if model.schema_version == 2 {
        Some(v2::evaluate(
            &model,
            &canonical_flows,
            &node_stocks,
            external_input,
            external_output,
            &order,
            mass_overall,
        )?)
    } else {
        None
    };
    let overall = if let Some(v2) = &v2_audit {
        if v2.axes.physical_consistency == v2::PhysicalStatus::Fail
            || v2.axes.regulatory_applicability == v2::RegulatoryStatus::Conflict
        {
            Verdict::Unbalanced
        } else if v2.axes.physical_consistency == v2::PhysicalStatus::Possible {
            mass_overall.max(Verdict::PossibleBalance)
        } else {
            mass_overall
        }
    } else {
        mass_overall
    };
    normalized.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Report {
        schema_version: 1,
        basis: model.basis,
        canonical_unit: model.basis.unit().into(),
        tolerance: model.tolerance,
        relative_tolerance: model.relative_tolerance,
        overall,
        topological_order: order,
        network,
        nodes,
        flows: normalized,
        v2_audit,
    })
}

pub fn report_text(report: &Report) -> String {
    use formats::display as d;
    use std::fmt::Write as _;
    let title = if report.v2_audit.is_some() {
        "Provena Cascade by Brookvane (brookvane.ru) — material flow audit"
    } else {
        "Brookvane Cascade — static mass audit"
    };
    let mut s = format!(
        "{title}\nBasis: {} | tolerance: {} | overall: {}",
        report.canonical_unit,
        report.tolerance,
        report.overall.label()
    );
    if report.relative_tolerance > 0.0 {
        write!(
            &mut s,
            " | relative tolerance: {}",
            report.relative_tolerance
        )
        .expect("write string");
    }
    s.push('\n');
    for r in report.nodes.iter().chain([&report.network]) {
        write!(
            &mut s,
            "{}: in={} out={} residual={} bounds=[{},{}] {}",
            r.id,
            d(r.input.nominal),
            d(r.output.nominal),
            d(r.residual.nominal),
            d(r.residual.lower),
            d(r.residual.upper),
            r.verdict.label()
        )
        .expect("write string");
        if let Some(t) = r.effective_tolerance {
            write!(&mut s, " effective_tolerance={}", d(t)).expect("write string");
        }
        s.push('\n');
    }
    if let Some(v2) = &report.v2_audit {
        writeln!(
            &mut s,
            "v2_axes: physical={} data_quality={} regulatory={} economics={} (not a legal assessment)",
            v2.axes.physical_consistency.as_str(),
            v2.axes.data_quality.as_str(),
            v2.axes.regulatory_applicability.as_str(),
            v2.axes.economics.as_str()
        )
        .expect("write string");
        for eb in &v2.elemental_balances {
            writeln!(
                &mut s,
                "element {}: status={} network_in={} network_out={} network_residual={}",
                eb.element,
                eb.status.as_str(),
                d(eb.network.input.nominal),
                d(eb.network.output.nominal),
                d(eb.network.residual.nominal)
            )
            .expect("write string");
        }
        for c in &v2.conflicts {
            writeln!(&mut s, "conflict [{}]: {}", c.code, c.message).expect("write string");
        }
    }
    s
}
pub fn report_csv(report: &Report) -> String {
    use std::fmt::Write as _;
    // IDs have strictly restricted ASCII syntax. No quoting or formula escape
    // ambiguity is possible; numeric cells are machine-readable.
    let mut s = String::from("scope,id,unit,tolerance,input_nominal,input_lower,input_upper,output_nominal,output_lower,output_upper,residual_nominal,residual_lower,residual_upper,verdict,effective_tolerance,relative_tolerance\n");
    for r in report.nodes.iter().chain([&report.network]) {
        let scope = if r.id == "__network__" {
            "network"
        } else {
            "node"
        };
        writeln!(
            &mut s,
            "{scope},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.id,
            report.canonical_unit,
            report.tolerance,
            r.input.nominal,
            r.input.lower,
            r.input.upper,
            r.output.nominal,
            r.output.lower,
            r.output.upper,
            r.residual.nominal,
            r.residual.lower,
            r.residual.upper,
            r.verdict.label(),
            r.effective_tolerance.unwrap_or(report.tolerance),
            report.relative_tolerance
        )
        .expect("write string");
    }
    s
}
