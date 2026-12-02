mod args;
mod commands;

use std::process::ExitCode;

pub const HELP: &str = "binfab - read Trove .binfab prefabs

USAGE:
  binfab dump <file.binfab|-> [--raw] [--compact] [--prefab] [--path prefabs/...]
  binfab ls <archive-dir> [filter]
  binfab cat <archive-dir> <entry> [--raw] [--compact] [--prefab]
  binfab extract <archive-dir> <out-dir> [filter] [--json] [--raw]
  binfab schema <component name|component id|class name>
  binfab schema --all
  binfab scan <folder> [--roundtrip]
  binfab encode <source.yaml|file.json|-> -o <out.binfab> [--path prefabs/...] [--strict]

COMMANDS:
  dump      parse one file and print it as JSON (named by default)
  ls        list the entries of an archive folder (the one holding index.tfi)
  cat       print one archive entry as JSON
  extract   write archive entries to <out-dir> (as JSON with --json)
  schema    list the fields the name table knows for a component or class
  scan      parse every .binfab under a folder; report failures and name coverage
            (--roundtrip also re-encodes each file and checks the bytes match)
  encode    build a .binfab from a prefab source (YAML) or from `dump` JSON (named or --raw)

OPTIONS:
  --raw       keep section.index keys and plain enum numbers
  --compact   one-line JSON
  --prefab    (dump, cat) print the file as a prefab source (YAML) instead of JSON
  --json      (extract) write parsed JSON instead of the raw bytes
  --path      the file's client path, used to name data tables (recipes, skins, ...)
  --all       (schema) every component, as Markdown
  -o          (encode) output file
  --strict    (encode) fail on names the schema does not know instead of skipping them
";

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some((cmd, rest)) = argv.split_first() else {
        eprint!("{HELP}");
        return ExitCode::FAILURE;
    };
    let args = args::Args::parse(rest);
    let result = match cmd.as_str() {
        "dump" => commands::dump::run(&args),
        "ls" => commands::archive::ls(&args),
        "cat" => commands::archive::cat(&args),
        "extract" => commands::archive::extract(&args),
        "schema" => commands::schema::run(&args),
        "scan" => commands::scan::run(&args),
        "encode" => commands::encode::run(&args),
        "-h" | "--help" | "help" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command {other}\n\n{HELP}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
