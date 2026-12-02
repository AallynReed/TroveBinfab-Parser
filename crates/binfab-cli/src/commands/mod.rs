pub mod archive;
pub mod dump;
pub mod encode;
pub mod scan;
pub mod schema;

use trove_binfab::{Options, parse, to_json};

use crate::args::Args;

/// Parse `bytes` and render them as JSON text per the flags.
pub fn render(bytes: &[u8], path: Option<String>, args: &Args) -> Result<String, String> {
    let b = parse(bytes).map_err(|e| e.to_string())?;
    if args.prefab {
        return Ok(trove_binfab::to_prefab(&b, path.as_deref()).trim_end().to_owned());
    }
    let v = to_json(&b, &Options { named: !args.raw, path });
    if args.compact { serde_json::to_string(&v) } else { serde_json::to_string_pretty(&v) }.map_err(|e| e.to_string())
}
