//! Additional input and output formats.
use crate::{Basis, Flow, Model, Node, Report, Verdict};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Combined input schema for schema v1 and v2, embedded in the binary.
pub const MODEL_SCHEMA: &str = include_str!("../docs/model.schema.json");
/// Original schema v1, retained for compatibility.
pub const MODEL_SCHEMA_V1: &str = include_str!("../docs/model.v1.schema.json");
/// Schema v2 input definition.
pub const MODEL_SCHEMA_V2: &str = include_str!("../docs/model.v2.schema.json");

/// Round human-readable output only; JSON and CSV retain full precision.
pub(crate) fn display(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let rounded: f64 = format!("{x:.11e}").parse().unwrap_or(x);
    format!("{rounded}")
}

fn csv_records(input: &str, delimiter: char) -> Result<Vec<(usize, Vec<String>)>, String> {
    #[derive(PartialEq)]
    enum State {
        Start,
        Plain,
        Quoted,
        Closed,
    }
    let mut records = Vec::new();
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut state = State::Start;
    let mut chars = input.chars().peekable();
    let mut line = 1;
    let mut start = 1;
    let mut active = false;
    while let Some(c) = chars.next() {
        if state == State::Quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    state = State::Closed;
                }
            } else {
                if c == '\n' {
                    line += 1;
                }
                field.push(c);
            }
            continue;
        }
        if c == delimiter {
            fields.push(std::mem::take(&mut field));
            state = State::Start;
            active = true;
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if !active {
                return Err(format!("invalid CSV at line {line}: empty record"));
            }
            fields.push(std::mem::take(&mut field));
            records.push((start, std::mem::take(&mut fields)));
            state = State::Start;
            active = false;
            line += 1;
            start = line;
        } else if c == '"' && state == State::Start {
            state = State::Quoted;
            active = true;
        } else if c == '"' || state == State::Closed {
            return Err(format!("invalid CSV at line {line}: misplaced quote"));
        } else {
            field.push(c);
            state = State::Plain;
            active = true;
        }
    }
    if state == State::Quoted {
        return Err(format!(
            "invalid CSV at line {start}: unterminated quoted field"
        ));
    }
    if active {
        fields.push(field);
        records.push((start, fields));
    }
    Ok(records)
}

/// Parse a flow table exported from a spreadsheet.
/// Required columns: id, from, to, quantity, unit; optional: uncertainty.
/// Empty endpoints denote the external boundary. Processes are derived from flows.
/// The header determines the delimiter: comma, semicolon or tab.
pub fn parse_csv(input: &str, basis: Basis, tolerance: f64) -> Result<Model, String> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let header = input.lines().next().unwrap_or("");
    let delimiter = if header.contains(',') {
        ','
    } else if header.contains(';') {
        ';'
    } else if header.contains('\t') {
        '\t'
    } else {
        ','
    };
    let records = csv_records(input, delimiter)?;
    let Some(((_, columns), rows)) = records.split_first() else {
        return Err("invalid CSV: missing header".into());
    };
    let mut index = BTreeMap::new();
    for (i, name) in columns.iter().enumerate() {
        if !matches!(
            name.as_str(),
            "id" | "from" | "to" | "quantity" | "unit" | "uncertainty"
        ) {
            return Err(format!("invalid CSV: unknown column {name:?}"));
        }
        if index.insert(name.as_str(), i).is_some() {
            return Err(format!("invalid CSV: duplicate column {name:?}"));
        }
    }
    for required in ["id", "from", "to", "quantity", "unit"] {
        if !index.contains_key(required) {
            return Err(format!("invalid CSV: missing column {required:?}"));
        }
    }
    let mut flows = Vec::new();
    let mut nodes = BTreeSet::new();
    for (line, row) in rows {
        if row.len() != columns.len() {
            return Err(format!(
                "invalid CSV at line {line}: expected {} columns, found {}",
                columns.len(),
                row.len()
            ));
        }
        let get = |name: &str| -> &str { index.get(name).map(|i| row[*i].trim()).unwrap_or("") };
        let number = |name: &str| -> Result<f64, String> {
            get(name).parse::<f64>().map_err(|_| {
                format!("invalid CSV at line {line}: {name} must be a number (use a decimal point)")
            })
        };
        let endpoint = |name: &str| {
            let v = get(name);
            if v.is_empty() {
                None
            } else {
                Some(v.to_string())
            }
        };
        let from = endpoint("from");
        let to = endpoint("to");
        if let Some(v) = &from {
            nodes.insert(v.clone());
        }
        if let Some(v) = &to {
            nodes.insert(v.clone());
        }
        let uncertainty = if get("uncertainty").is_empty() {
            0.0
        } else {
            number("uncertainty")?
        };
        flows.push(Flow {
            id: get("id").to_string(),
            from,
            to,
            quantity: number("quantity")?,
            unit: get("unit").to_string(),
            uncertainty,
            class: None,
            hazard: None,
            codes: None,
            components: None,
            radioactivity: None,
            moisture: None,
            evidence: None,
            mass_basis: None,
            recycle: None,
        });
    }
    Ok(Model {
        schema_version: 1,
        basis,
        tolerance,
        relative_tolerance: 0.0,
        nodes: nodes
            .into_iter()
            .map(|id| Node {
                id,
                kind: None,
                stock: None,
            })
            .collect(),
        facilities: None,
        profiles: None,
        evidence_registry: None,
        fx_rates: None,
        scenarios: None,
        flows,
    })
}

const STYLES: [(Verdict, &str, &str); 3] = [
    (Verdict::Balanced, "#d9f2e3", "#2e7d4f"),
    (Verdict::PossibleBalance, "#fff0c2", "#9a6b00"),
    (Verdict::Unbalanced, "#f8d7da", "#b02a37"),
];

fn graph(report: &Report, dot: bool) -> String {
    let ids: BTreeMap<&str, String> = report
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), format!("n{i}")))
        .collect();
    let mut s = String::new();
    if dot {
        let graph_name = if report.v2_audit.is_some() {
            "provena_cascade"
        } else {
            "brookvane_cascade"
        };
        writeln!(
            &mut s,
            "digraph {graph_name} {{\n  rankdir=LR;\n  node [fontname=\"Helvetica\"];\n  edge [fontname=\"Helvetica\"];"
        )
        .expect("write string");
    } else {
        s.push_str("flowchart LR\n");
        for (v, fill, stroke) in STYLES {
            writeln!(
                &mut s,
                "  classDef {} fill:{fill},stroke:{stroke},color:#111",
                v.label()
            )
            .expect("write string");
        }
    }
    for n in &report.nodes {
        let (_, fill, stroke) = STYLES
            .iter()
            .find(|(v, _, _)| *v == n.verdict)
            .expect("known verdict");
        let id = &ids[n.id.as_str()];
        let residual = display(n.residual.nominal);
        if dot {
            writeln!(
                &mut s,
                "  {id} [shape=box, style=\"rounded,filled\", fillcolor=\"{fill}\", color=\"{stroke}\", label=\"{}\\nresidual {residual} {}\\n{}\"];",
                n.id,
                report.canonical_unit,
                n.verdict.label()
            )
        } else {
            writeln!(
                &mut s,
                "  {id}[\"{}<br/>residual {residual} {}<br/>{}\"]:::{}",
                n.id,
                report.canonical_unit,
                n.verdict.label(),
                n.verdict.label()
            )
        }
        .expect("write string");
    }
    for (i, f) in report.flows.iter().enumerate() {
        let mut endpoint = |node: &Option<String>, side: &str, title: &str| -> String {
            match node {
                Some(id) => ids[id.as_str()].clone(),
                None => {
                    let id = format!("{side}{i}");
                    if dot {
                        writeln!(
                            &mut s,
                            "  {id} [shape=ellipse, style=dashed, label=\"{title}\"];"
                        )
                    } else {
                        writeln!(&mut s, "  {id}([\"{title}\"])")
                    }
                    .expect("write string");
                    id
                }
            }
        };
        let from = endpoint(&f.from, "supply", "external supply");
        let to = endpoint(&f.to, "destination", "external destination");
        let label = format!(
            "{}: {} {}",
            f.id,
            display(f.canonical.nominal),
            report.canonical_unit
        );
        if dot {
            writeln!(&mut s, "  {from} -> {to} [label=\"{label}\"];")
        } else {
            writeln!(&mut s, "  {from} -->|\"{label}\"| {to}")
        }
        .expect("write string");
    }
    if dot {
        s.push_str("}\n");
    }
    s
}

/// Export a Graphviz DOT diagram. Each external stream has its own boundary endpoint.
pub fn report_dot(report: &Report) -> String {
    graph(report, true)
}

/// Export a Mermaid flowchart without Markdown fences.
pub fn report_mermaid(report: &Report) -> String {
    graph(report, false)
}

/// Export original and normalized values for every flow.
pub fn report_flows_csv(report: &Report) -> String {
    let mut s = String::from(
        "id,from,to,original_quantity,original_unit,original_uncertainty,canonical_unit,canonical_nominal,canonical_lower,canonical_upper\n",
    );
    for f in &report.flows {
        writeln!(
            &mut s,
            "{},{},{},{},{},{},{},{},{},{}",
            f.id,
            f.from.as_deref().unwrap_or(""),
            f.to.as_deref().unwrap_or(""),
            f.original_quantity,
            f.original_unit,
            f.original_uncertainty,
            report.canonical_unit,
            f.canonical.nominal,
            f.canonical.lower,
            f.canonical.upper
        )
        .expect("write string");
    }
    s
}

/// Sanitize an arbitrary string for CSV export to prevent spreadsheet formula injection (CSV injection).
/// Cells starting with `=`, `+`, `-`, `@`, tab, or CR are prefixed with a single quote `'`.
pub fn sanitize_csv_cell(value: &str) -> String {
    let dangerous = value
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '\t' | '\r'))
        || value
            .trim_start()
            .chars()
            .next()
            .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let guarded = if dangerous {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// Deterministic, CSV-injection-safe export of a scenario comparison.
pub fn report_economics_csv(cmp: &crate::economics::ScenarioComparison) -> String {
    use std::fmt::Write as _;
    let mut s = String::from(
        "scenario_id,name,currency,period,boundary_id,matrix_tonnes,total_revenue_mln,opex_mln,contribution_mln,unsold_streams\n",
    );
    for sc in &cmp.scenarios {
        let opex = sc
            .opex
            .map(|m| m.format_millions(6))
            .unwrap_or_else(|| "null".into());
        let contrib = sc
            .contribution
            .map(|m| m.format_millions(6))
            .unwrap_or_else(|| "null".into());
        writeln!(
            &mut s,
            "{},{},{},{},{},{},{},{},{},{}",
            sanitize_csv_cell(&sc.id),
            sanitize_csv_cell(&sc.name),
            sanitize_csv_cell(&sc.currency),
            sanitize_csv_cell(&cmp.period),
            sanitize_csv_cell(&cmp.boundary_id),
            sc.matrix_tonnes,
            sc.total_revenue_mln_6dp,
            opex,
            contrib,
            sc.unsold_stream_count
        )
        .expect("write string");
    }
    s
}
