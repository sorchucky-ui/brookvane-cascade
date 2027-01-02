use brookvane_cascade::{
    audit, parse, parse_csv, profiles, report_csv, report_dot, report_executive_html,
    report_flows_csv, report_mermaid, report_text, Basis, Model, MODEL_SCHEMA, MODEL_SCHEMA_V1,
    MODEL_SCHEMA_V2,
};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

const MAX_BYTES: u64 = 4 * 1024 * 1024;
const HELP: &str = concat!(
    "Provena Cascade by Brookvane (https://brookvane.ru)\nCLI: brookvane-cascade ",
    env!("CARGO_PKG_VERSION"),
    "
Usage:
  brookvane-cascade audit <model|-> [options]
  brookvane-cascade validate <model|-> [input options]
  brookvane-cascade convert <model|-> [input options] [--to-schema 1|2] [--output <file>]
  brookvane-cascade schema [--schema 1|2]
  brookvane-cascade profiles list [--format text|json]
  brookvane-cascade profiles show [<profile-id>] [--jurisdiction <id>] [--sector <id>] [--format text|json] [--output <file>]

Options:
  --format <format>       audit output: text (default), json, csv, flows-csv, dot, mermaid, executive-html
  --input <json|csv>      input format (default: json, independent of file extension)
  --basis <mass|mass_rate>
                          accounting basis; required for CSV input
  --tolerance <number>    absolute tolerance in kg or kg/h; required for CSV input
  --relative-tolerance <number>
                          override the optional relative tolerance (fraction, 0.01 = 1%)
  --to-schema <1|2>       convert: target schema; v1 to v2 adds no data
  --schema <1|2>          schema: print the schema for one version only
  --jurisdiction <id>     ru, cn, eu, us, generic; repeatable
  --sector <id>           mining, precious, ree, metals, batteries,
                          ash-construction-plastics; repeatable
  --output <file>         write to a new file; existing files are never overwritten
  -h, --help              show help
  -V, --version           show version

Exit codes: 0 balanced, 1 unbalanced, 2 invalid input / I/O, 3 possible_balance.
validate and convert return 0 for any structurally valid model.
Use '-' to read JSON or CSV from standard input. No network or external files needed.
Explicit jurisdiction and sector options list profile regulations on stderr during
audit and validate; they do not change the mass-balance report or exit code.
Profile listings are not a legal assessment.
"
);

fn input(path: &str) -> Result<String, String> {
    let source: Box<dyn Read> = if path == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(fs::File::open(Path::new(path)).map_err(|e| format!("{path}: {e}"))?)
    };
    let mut data = Vec::new();
    source
        .take(MAX_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > MAX_BYTES {
        return Err("input exceeds 4 MiB".into());
    }
    String::from_utf8(data).map_err(|_| "input is not valid UTF-8".into())
}

fn number(value: &str, option: &str) -> Result<f64, String> {
    value
        .parse::<f64>()
        .map_err(|_| format!("{option} must be a number"))
}

fn emit(result: &str, output: Option<&str>) -> Result<(), String> {
    if let Some(path) = output {
        if path.is_empty() {
            return Err("--output must name a file".into());
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| format!("{path}: cannot create output file: {e}"))?;
        if let Err(e) = file
            .write_all(result.as_bytes())
            .and_then(|()| file.flush())
        {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(format!("{path}: {e}"));
        }
        return Ok(());
    }
    let mut stdout = io::stdout().lock();
    match stdout
        .write_all(result.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => Ok(()),
        // The consumer closed the pipe (for example, head). Keep the audit exit code.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|s| s + "\n")
        .map_err(|e| e.to_string())
}

fn run(args: &[String]) -> Result<i32, String> {
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        emit(HELP, None)?;
        return Ok(0);
    }
    if args == ["--version"] || args == ["-V"] {
        emit(
            concat!("brookvane-cascade ", env!("CARGO_PKG_VERSION"), "\n"),
            None,
        )?;
        return Ok(0);
    }
    let command = args[0].as_str();
    if command == "schema" && args.len() == 1 {
        emit(MODEL_SCHEMA, None)?;
        return Ok(0);
    }
    if command == "schema" {
        let selected = match args {
            [_, flag, value] if flag == "--schema" => Some(value.as_str()),
            [_, flag] => flag.strip_prefix("--schema="),
            _ => None,
        };
        return match selected {
            Some("1") => {
                emit(MODEL_SCHEMA_V1, None)?;
                Ok(0)
            }
            Some("2") => {
                emit(MODEL_SCHEMA_V2, None)?;
                Ok(0)
            }
            Some(_) => Err("--schema must be 1 or 2".into()),
            None => Err("invalid arguments; use --help".into()),
        };
    }
    if command == "profiles" {
        return profiles_command(&args[1..]);
    }
    if !matches!(command, "audit" | "validate" | "convert") {
        return Err("invalid arguments; use --help".into());
    }
    if args.len() == 2 && matches!(args[1].as_str(), "--help" | "-h") {
        emit(HELP, None)?;
        return Ok(0);
    }

    let mut path: Option<&str> = None;
    let mut options: BTreeMap<&str, &str> = BTreeMap::new();
    let mut jurisdictions: Vec<String> = Vec::new();
    let mut sectors: Vec<String> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg.starts_with("--") {
            let (name, value) = if let Some((name, value)) = arg.split_once('=') {
                (name, value)
            } else {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| format!("{arg} requires a value; use --help"))?;
                (arg, value.as_str())
            };
            let allowed = match name {
                "--input" | "--basis" | "--tolerance" | "--relative-tolerance" => true,
                "--format" => command == "audit",
                "--output" => matches!(command, "audit" | "convert"),
                "--to-schema" => command == "convert",
                "--jurisdiction" | "--sector" => matches!(command, "audit" | "validate"),
                _ => false,
            };
            if !allowed {
                return Err(format!(
                    "invalid arguments: unsupported option {name}; use --help"
                ));
            }
            if name == "--jurisdiction" || name == "--sector" {
                add_selection(name, value, &mut jurisdictions, &mut sectors)?;
            } else if options.insert(name, value).is_some() {
                return Err(format!("invalid arguments: duplicate option {name}"));
            }
        } else if (arg.starts_with('-') && arg != "-") || path.replace(arg).is_some() {
            return Err("invalid arguments; use --help".into());
        }
        i += 1;
    }
    let path = path.ok_or("invalid arguments; use --help")?;
    let selection = if jurisdictions.is_empty() && sectors.is_empty() {
        None
    } else {
        Some(profiles::select(&jurisdictions, &sectors)?)
    };
    let target_schema = match options.get("--to-schema").copied() {
        None => None,
        Some("1") => Some(1),
        Some("2") => Some(2),
        Some(_) => return Err("--to-schema must be 1 or 2".into()),
    };
    let format = options.get("--format").copied().unwrap_or("text");
    if !matches!(
        format,
        "text" | "json" | "csv" | "flows-csv" | "dot" | "mermaid" | "executive-html"
    ) {
        return Err(
            "format must be text, json, csv, flows-csv, dot, mermaid or executive-html".into(),
        );
    }
    let input_format = options.get("--input").copied().unwrap_or("json");
    let mut model: Model = match input_format {
        "json" => {
            if options.contains_key("--basis") || options.contains_key("--tolerance") {
                return Err("--basis and --tolerance apply only to --input csv".into());
            }
            parse(&input(path)?)?
        }
        "csv" => {
            let basis = match options.get("--basis").copied() {
                Some("mass") => Basis::Mass,
                Some("mass_rate") => Basis::MassRate,
                Some(_) => return Err("--basis must be mass or mass_rate".into()),
                None => return Err("CSV input requires --basis mass or mass_rate".into()),
            };
            let tolerance = options
                .get("--tolerance")
                .ok_or("CSV input requires an explicit --tolerance")?;
            parse_csv(&input(path)?, basis, number(tolerance, "--tolerance")?)?
        }
        _ => return Err("input format must be json or csv".into()),
    };
    if let Some(value) = options.get("--relative-tolerance") {
        model.relative_tolerance = number(value, "--relative-tolerance")?;
    }
    let converted = if command == "convert" {
        match target_schema {
            Some(2) => {
                model = brookvane_cascade::v2::convert_to_v2_ref(&model)?;
            }
            Some(1) if model.schema_version != 1 => {
                return Err("downgrading schema v2 to schema v1 is not supported".into());
            }
            _ => {}
        }
        Some(json(&model)?)
    } else {
        None
    };
    if let Some(selection) = &selection {
        // Validate the model before printing any profile information.
        let copy: Model =
            serde_json::from_value(serde_json::to_value(&model).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        brookvane_cascade::audit(copy)?;
        io::stderr()
            .write_all(profiles::selection_text(selection).as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let report = audit(model)?;
    let output = options.get("--output").copied();
    match command {
        "validate" => {
            emit(
                &format!(
                    "valid model: {} processes, {} flows; overall: {}\n",
                    report.nodes.len(),
                    report.flows.len(),
                    report.overall.label()
                ),
                None,
            )?;
            Ok(0)
        }
        "convert" => {
            emit(converted.as_deref().expect("converted model"), output)?;
            Ok(0)
        }
        _ => {
            let result = match format {
                "text" => report_text(&report),
                "csv" => report_csv(&report),
                "flows-csv" => report_flows_csv(&report),
                "dot" => report_dot(&report),
                "mermaid" => report_mermaid(&report),
                "executive-html" => report_executive_html(&report)?,
                "json" => json(&report)?,
                _ => unreachable!(),
            };
            emit(&result, output)?;
            Ok(report.overall.exit_code())
        }
    }
}

fn add_selection(
    name: &str,
    value: &str,
    jurisdictions: &mut Vec<String>,
    sectors: &mut Vec<String>,
) -> Result<(), String> {
    let (kind, list) = if name == "--jurisdiction" {
        (profiles::ProfileKind::Jurisdiction, jurisdictions)
    } else {
        (profiles::ProfileKind::Sector, sectors)
    };
    for item in value.split(',') {
        profiles::load(kind, item)?;
        if list.iter().any(|v| v == item) {
            return Err(format!("invalid arguments: duplicate {name} value {item}"));
        }
        list.push(item.to_string());
    }
    Ok(())
}

fn profiles_command(args: &[String]) -> Result<i32, String> {
    if args.is_empty() {
        return Err("invalid arguments; use --help".into());
    }
    if matches!(args[0].as_str(), "--help" | "-h")
        || (args.len() == 2 && matches!(args[1].as_str(), "--help" | "-h"))
    {
        emit(HELP, None)?;
        return Ok(0);
    }
    let action = args[0].as_str();
    if !matches!(action, "list" | "show") {
        return Err("invalid arguments; use --help".into());
    }
    let mut id: Option<&str> = None;
    let mut options: BTreeMap<&str, &str> = BTreeMap::new();
    let mut jurisdictions = Vec::new();
    let mut sectors = Vec::new();
    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg.starts_with("--") {
            let (name, value) = if let Some((name, value)) = arg.split_once('=') {
                (name, value)
            } else {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| format!("{arg} requires a value; use --help"))?;
                (arg, value.as_str())
            };
            match name {
                "--jurisdiction" | "--sector" if action == "show" => {
                    add_selection(name, value, &mut jurisdictions, &mut sectors)?;
                }
                "--format" => {
                    if options.insert(name, value).is_some() {
                        return Err(format!("invalid arguments: duplicate option {name}"));
                    }
                }
                "--output" if action == "show" => {
                    if options.insert(name, value).is_some() {
                        return Err(format!("invalid arguments: duplicate option {name}"));
                    }
                }
                _ => {
                    return Err(format!(
                        "invalid arguments: unsupported option {name}; use --help"
                    ))
                }
            }
        } else if action != "show" || arg.starts_with('-') || id.replace(arg).is_some() {
            return Err("invalid arguments; use --help".into());
        }
        i += 1;
    }
    let format = options.get("--format").copied().unwrap_or("text");
    if !matches!(format, "text" | "json") {
        return Err("profiles format must be text or json".into());
    }
    if action == "list" {
        let all = profiles::load_all()?;
        let result = if format == "json" {
            let items: Vec<_> = all
                .iter()
                .map(|p| {
                    serde_json::json!({
                        "id": p.profile.id,
                        "kind": p.profile.kind,
                        "name": p.profile.name,
                        "version": p.profile.version,
                        "as_of": p.profile.as_of,
                        "regulations": p.profile.regulations.len(),
                        "regulation_refs": p.profile.regulation_refs.len(),
                        "sha256": p.sha256
                    })
                })
                .collect();
            json(&items)?
        } else {
            use std::fmt::Write as _;
            let mut out = String::new();
            for p in &all {
                let kind = match p.profile.kind {
                    profiles::ProfileKind::Jurisdiction => "jurisdiction",
                    profiles::ProfileKind::Sector => "sector",
                };
                writeln!(
                    out,
                    "{kind}\t{}\t{}\tversion {}\t{} regulations\t{} references",
                    p.profile.id,
                    p.profile.name,
                    p.profile.version,
                    p.profile.regulations.len(),
                    p.profile.regulation_refs.len()
                )
                .expect("write string");
            }
            out
        };
        emit(&result, None)?;
        return Ok(0);
    }

    let mut direct = None;
    if let Some(id) = id {
        if !jurisdictions.is_empty() || !sectors.is_empty() {
            return Err("use either a profile id or --jurisdiction/--sector".into());
        }
        let all = profiles::load_all()?;
        let found = all
            .into_iter()
            .find(|p| p.profile.id == id)
            .ok_or_else(|| format!("unknown profile {id:?}; use profiles list"))?;
        match found.profile.kind {
            profiles::ProfileKind::Jurisdiction => jurisdictions.push(id.to_string()),
            profiles::ProfileKind::Sector => sectors.push(id.to_string()),
        }
        direct = Some(found);
    }
    let selection = profiles::select(&jurisdictions, &sectors)?;
    let result = if format == "json" {
        if let Some(p) = direct {
            json(&p)?
        } else {
            json(&selection)?
        }
    } else {
        profiles::selection_text(&selection)
    };
    emit(&result, options.get("--output").copied())?;
    Ok(0)
}

fn main() {
    let mut args = Vec::new();
    for arg in std::env::args_os().skip(1) {
        match arg.into_string() {
            Ok(arg) => args.push(arg),
            Err(_) => {
                eprintln!("error: arguments must be valid Unicode");
                std::process::exit(2);
            }
        }
    }
    match run(&args) {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
    }
}
