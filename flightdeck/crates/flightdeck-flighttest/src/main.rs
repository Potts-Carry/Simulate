//! Offline report, list and redaction commands.
use flightdeck_flighttest::{redact, report};
use std::io::Write;
use std::{env, io, path::Path};

fn main() -> io::Result<()> {
    let usage = || {
        io::Error::other(
            "report <flight>... [--reference dir] [--markdown] | list [--needs-reference] [flight...] | redact <flight> <out>",
        )
    };
    let mut args = env::args().skip(1);
    let cmd = args.next().ok_or_else(usage)?;
    let mut paths = Vec::new();
    let mut reference = None;
    let mut markdown = false;
    let mut needs = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--reference" => reference = Some(args.next().ok_or_else(usage)?),
            "--markdown" => markdown = true,
            "--json" => markdown = false,
            "--needs-reference" if cmd == "list" => needs = true,
            _ if arg.starts_with('-') => return Err(usage()),
            _ => paths.push(arg),
        }
    }
    let paths = paths.iter().map(Path::new).collect::<Vec<_>>();
    match (cmd.as_str(), paths.as_slice()) {
        ("redact", [src, out]) => return redact(src, out),
        ("report", []) | ("list", []) if cmd == "report" || needs => return Err(usage()),
        ("report" | "list", _) => {}
        _ => return Err(usage()),
    }
    let r = report(&paths, reference.as_deref().map(Path::new))?;
    if needs {
        for line in r.references {
            writeln!(io::stdout(), "{line}")?;
        }
    } else if markdown {
        write!(io::stdout(), "{}", r.markdown())?;
    } else {
        serde_json::to_writer_pretty(io::stdout(), &r)?;
    }
    Ok(())
}
