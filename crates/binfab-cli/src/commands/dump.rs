use std::io::Read;

use crate::args::Args;

pub fn run(args: &Args) -> Result<(), String> {
    let file = args.arg(0, "file")?;
    let bytes = if file == "-" {
        let mut b = Vec::new();
        std::io::stdin().read_to_end(&mut b).map_err(|e| e.to_string())?;
        b
    } else {
        std::fs::read(file).map_err(|e| format!("{file}: {e}"))?
    };
    let path = args.path.clone().or_else(|| (file != "-").then(|| file.to_owned()));
    println!("{}", super::render(&bytes, path, args)?);
    Ok(())
}
