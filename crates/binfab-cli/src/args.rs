/// Flags shared by every command; everything else is positional.
#[derive(Default)]
pub struct Args {
    pub raw: bool,
    pub compact: bool,
    pub json: bool,
    pub all: bool,
    pub roundtrip: bool,
    pub strict: bool,
    pub prefab: bool,
    pub out: Option<String>,
    pub path: Option<String>,
    pub positional: Vec<String>,
}

impl Args {
    pub fn parse(argv: &[String]) -> Args {
        let mut a = Args::default();
        let mut it = argv.iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--raw" => a.raw = true,
                "--compact" => a.compact = true,
                "--json" => a.json = true,
                "--all" => a.all = true,
                "--roundtrip" => a.roundtrip = true,
                "--strict" => a.strict = true,
                "--prefab" => a.prefab = true,
                "-o" | "--out" => a.out = it.next().cloned(),
                "--path" => a.path = it.next().cloned(),
                _ => a.positional.push(arg.clone()),
            }
        }
        a
    }

    pub fn arg(&self, i: usize, what: &str) -> Result<&str, String> {
        self.positional.get(i).map(String::as_str).ok_or_else(|| format!("missing {what}\n\n{}", crate::HELP))
    }
}
