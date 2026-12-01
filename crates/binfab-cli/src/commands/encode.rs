use std::io::Read;

use trove_binfab::{encode, from_json, from_yaml};

use crate::args::Args;

pub fn run(args: &Args) -> Result<(), String> {
    let input = args.arg(0, "input file")?;
    let output = args.out.as_deref().ok_or("encode needs -o <out.binfab>")?;
    let text = if input == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
        s
    } else {
        std::fs::read_to_string(input).map_err(|e| format!("{input}: {e}"))?
    };
    // The client path names data tables; default to the output's own path.
    let path = args.path.clone().unwrap_or_else(|| output.replace('\\', "/"));
    let is_json = input.to_ascii_lowercase().ends_with(".json") || text.trim_start().starts_with('{');
    let (built, report) = if is_json {
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{input}: {e}"))?;
        from_json(&v, Some(&path), args.strict)?
    } else {
        from_yaml(&text, Some(&path), args.strict)?
    };
    let bytes = encode(&built);
    std::fs::write(output, &bytes).map_err(|e| format!("{output}: {e}"))?;
    for s in &report.skipped {
        eprintln!("skipped: {s}");
    }
    eprintln!(
        "{output}: {} bytes{}",
        bytes.len(),
        if report.skipped.is_empty() { String::new() } else { format!(", {} skipped", report.skipped.len()) }
    );
    Ok(())
}
