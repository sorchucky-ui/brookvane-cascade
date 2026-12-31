//! Deterministic, static material-flow accounting. No process simulation.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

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
    fn factor(self, unit: &str) -> Option<f64> {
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub schema_version: u32,
    pub basis: Basis,
    /// Absolute tolerance in canonical units (kg or kg/h).
    pub tolerance: f64,
    pub nodes: Vec<Node>,
    pub flows: Vec<Flow>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
}
#[derive(Debug, Deserialize)]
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
            return Err("quantity and uncertainty must be finite and nonnegative; uncertainty <= quantity".into());
        }
        let x = Self {
            nominal: quantity * factor,
            lower: (quantity - uncertainty) * factor,
            upper: (quantity + uncertainty) * factor,
        };
        x.checked()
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
}
impl Balance {
    fn new(id: String, input: Interval, output: Interval, tolerance: f64) -> Result<Self, String> {
        let residual = input.subtract(output)?;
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
    pub schema_version: u32,
    pub basis: Basis,
    pub canonical_unit: String,
    pub tolerance: f64,
    pub overall: Verdict,
    pub topological_order: Vec<String>,
    pub network: Balance,
    pub nodes: Vec<Balance>,
    pub flows: Vec<NormalizedFlow>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}
#[derive(Default)]
struct Totals {
    input: Interval,
    output: Interval,
    has_input: bool,
    has_output: bool,
}
/// Parse strict JSON. Unknown fields fail instead of being silently ignored.
pub fn parse(input: &str) -> Result<Model, String> {
    serde_json::from_str(input).map_err(|e| format!("invalid JSON: {e}"))
}
/// Validate, normalize quantities, check a DAG, and audit all balances.
/// Shared internal flows are counted once at source and once at target, but not
/// added to external boundary totals. These are conservative interval bounds,
/// not statistical uncertainty or a feasibility solver.
pub fn audit(model: Model) -> Result<Report, String> {
    if model.schema_version != 1 {
        return Err("only schema_version 1 is supported".into());
    }
    if !model.tolerance.is_finite() || model.tolerance < 0.0 {
        return Err("tolerance must be finite and nonnegative".into());
    }
    if model.nodes.is_empty() || model.flows.is_empty() {
        return Err("nodes and flows must not be empty".into());
    }
    let mut totals: BTreeMap<String, Totals> = BTreeMap::new();
    let mut successors: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    for node in model.nodes {
        if !valid_id(&node.id) || node.id == "__network__" {
            return Err(format!("invalid/reserved node id {:?}", node.id));
        }
        if totals.insert(node.id.clone(), Totals::default()).is_some() {
            return Err(format!("duplicate node {}", node.id));
        }
        successors.insert(node.id.clone(), Vec::new());
        indegree.insert(node.id, 0);
    }
    let mut external_input = Interval::default();
    let mut external_output = Interval::default();
    let mut has_external_input = false;
    let mut has_external_output = false;
    let mut flow_ids = BTreeSet::new();
    let mut normalized = Vec::new();
    let mut flows = model.flows;
    flows.sort_by(|a, b| a.id.cmp(&b.id));
    for flow in flows {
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
                let t = totals.get_mut(id).ok_or_else(|| format!("flow {}: unknown source node {id}", flow.id))?;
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
                let t = totals.get_mut(id).ok_or_else(|| format!("flow {}: unknown target node {id}", flow.id))?;
                t.input = t.input.add(amount)?;
                t.has_input = true;
            }
            None => {
                external_output = external_output.add(amount)?;
                has_external_output = true;
            }
        }
        if let (Some(a), Some(b)) = (&flow.from, &flow.to) {
            successors.get_mut(a).expect("known node").push(b.clone());
            *indegree.get_mut(b).expect("known node") += 1;
        }
        normalized.push(NormalizedFlow {
            id: flow.id,
            from: flow.from,
            to: flow.to,
            original_quantity: flow.quantity,
            original_unit: flow.unit,
            original_uncertainty: flow.uncertainty,
            canonical: amount,
        });
    }
    if !has_external_input || !has_external_output {
        return Err("network must have external input and output".into());
    }
    for (id, t) in &totals {
        if !t.has_input || !t.has_output {
            return Err(format!("node {id} needs both an input and an output (include explicit residue streams)"));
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
        return Err("cycle detected: recycle loops require a different dynamic model".into());
    }
    let mut nodes = Vec::new();
    for id in &order {
        let t = &totals[id];
        nodes.push(Balance::new(id.clone(), t.input, t.output, model.tolerance)?);
    }
    // Boundary check uses only external streams, so common internal flows cancel.
    let network = Balance::new("__network__".into(), external_input, external_output, model.tolerance)?;
    let overall = nodes.iter().map(|n| n.verdict).chain([network.verdict]).max().expect("nonempty");
    normalized.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Report {
        schema_version: 1,
        basis: model.basis,
        canonical_unit: model.basis.unit().into(),
        tolerance: model.tolerance,
        overall,
        topological_order: order,
        network,
        nodes,
        flows: normalized,
    })
}

pub fn report_text(report: &Report) -> String {
    use std::fmt::Write as _;
    let mut s = format!("Brookvane Cascade — static mass audit\nBasis: {} | tolerance: {} | overall: {}\n", report.canonical_unit, report.tolerance, report.overall.label());
    for r in report.nodes.iter().chain([&report.network]) {
        writeln!(&mut s, "{}: in={} out={} residual={} bounds=[{},{}] {}", r.id, r.input.nominal, r.output.nominal, r.residual.nominal, r.residual.lower, r.residual.upper, r.verdict.label()).expect("write string");
    }
    s
}
pub fn report_csv(report: &Report) -> String {
    use std::fmt::Write as _;
    // IDs have strictly restricted ASCII syntax. No quoting or formula escape
    // ambiguity is possible; numeric cells are machine-readable.
    let mut s = String::from("scope,id,unit,tolerance,input_nominal,input_lower,input_upper,output_nominal,output_lower,output_upper,residual_nominal,residual_lower,residual_upper,verdict\n");
    for r in report.nodes.iter().chain([&report.network]) {
        let scope = if r.id == "__network__" { "network" } else { "node" };
        writeln!(&mut s, "{scope},{},{},{},{},{},{},{},{},{},{},{},{},{}",r.id,report.canonical_unit,report.tolerance,r.input.nominal,r.input.lower,r.input.upper,r.output.nominal,r.output.lower,r.output.upper,r.residual.nominal,r.residual.lower,r.residual.upper,r.verdict.label()).expect("write string");
    }
    s
}
