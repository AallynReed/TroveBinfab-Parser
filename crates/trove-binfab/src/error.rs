#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// No reading of the bytes fills them exactly: not a binfab, or corrupt.
    NotBinfab,
    /// The step budget or nesting limit ran out.
    TooComplex,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::NotBinfab => "not a binfab (no reading fills the input)",
            Error::TooComplex => "input too complex (step budget or nesting limit reached)",
        })
    }
}

impl std::error::Error for Error {}
