#![forbid(unsafe_code)]
mod mcp;
use rustce::{ACTIONS, MAX_REQUEST, VERSION};
use std::io::{self, Read};

fn cli() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "--help".into());
    match cmd.as_str() {
        "help" | "--help" | "-h" => {
            println!(
                "RustCE {VERSION}\n\nrustce <tool> < input.json\nrustce schema <tool>\nrustce mcp [--tools view,inspect,...]\n"
            );
            for (tool, explain) in ACTIONS {
                println!("  {tool:16}{explain}");
            }
            return Ok(());
        }
        "--version" | "-V" => {
            println!("rustce {VERSION}");
            return Ok(());
        }
        "schema" => {
            let key = args.next().ok_or("missing tool name")?;
            if args.next().is_some() || !ACTIONS.iter().any(|v| v.0 == key) {
                return Err("expected exactly one known tool name".into());
            }
            println!("{}", rustce::schema(&key));
            return Ok(());
        }
        _ => {}
    }
    if cmd == "mcp" {
        let names = match (args.next().as_deref(), args.next(), args.next()) {
            (None, None, None) => None,
            (Some("--tools"), Some(list), None) => Some(list),
            _ => return Err("expected mcp [--tools tool1,tool2]".into()),
        };
        return mcp::start(names.as_deref()).map_err(|err| err.to_string());
    }
    if args.next().is_some() {
        return Err("pass data on standard input, not as arguments".into());
    }
    if !ACTIONS.iter().any(|v| v.0 == cmd) {
        return Err("unknown tool; see rustce --help".into());
    }
    let input = if cmd == "status" {
        serde_json::json!({})
    } else {
        let mut bytes = vec![];
        io::stdin()
            .take(MAX_REQUEST as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > MAX_REQUEST {
            return Err("input exceeds 16 MiB".into());
        }
        serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
            .map_err(|e| format!("invalid input at line {}, column {}", e.line(), e.column()))?
    };
    let result = rustce::run(&cmd, input)?;
    serde_json::to_writer(io::stdout().lock(), &result).map_err(|e| e.to_string())?;
    println!();
    Ok(())
}

fn main() -> std::process::ExitCode {
    match cli() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("rustce: {msg}");
            std::process::ExitCode::from(2)
        }
    }
}
