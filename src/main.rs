use brookvane_cascade::{audit, parse, report_csv, report_text};
use std::io::{self, Read, Write};
use std::path::Path;

const MAX_BYTES: u64 = 4 * 1024 * 1024;
const HELP: &str = "brookvane-cascade 0.1.0\nUsage: brookvane-cascade audit <model.json|-> [--format text|json|csv]\nExit codes: 0 balanced, 1 unbalanced, 2 invalid input / I/O, 3 possible_balance.\nUse '-' to read JSON from standard input. No network or external files needed.\n";
fn input(path: &str) -> Result<String, String> {
    let source: Box<dyn Read> = if path == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(std::fs::File::open(Path::new(path)).map_err(|e| format!("{path}: {e}"))?)
    };
    let mut data = Vec::new();
    source.take(MAX_BYTES + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 > MAX_BYTES {
        return Err("input exceeds 4 MiB".into());
    }
    String::from_utf8(data).map_err(|_| "input is not valid UTF-8".into())
}

fn run(args: &[String]) -> Result<i32, String> {
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        io::stdout().write_all(HELP.as_bytes()).map_err(|e| e.to_string())?;
        return Ok(0);
    }
    if args == ["--version"] {
        println!("brookvane-cascade 0.1.0");
        return Ok(0);
    }
    if (args.len() != 2 && args.len() != 4) || args[0] != "audit" || (args.len() == 4 && args[2] != "--format") {
        return Err("invalid arguments; use --help".into());
    }
    let format = if args.len() == 4 { args[3].as_str() } else { "text" };
    if !matches!(format, "text" | "json" | "csv") {
        return Err("format must be text, json or csv".into());
    }
    let report = audit(parse(&input(&args[1])?)?)?;
    let result = match format {
        "text" => report_text(&report),
        "csv" => report_csv(&report),
        "json" => serde_json::to_string_pretty(&report).map_err(|e| e.to_string())? + "\n",
        _ => unreachable!(),
    };
    io::stdout().write_all(result.as_bytes()).map_err(|e| e.to_string())?;
    Ok(report.overall.exit_code())
}
fn main() {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
    }
}
