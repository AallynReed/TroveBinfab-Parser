//! Reader for Trove `.binfab` prefabs.
//!
//! A binfab is either an **entity** (a type id plus a list of components) or one
//! bare **object** (a data table such as a recipe). [`parse`] reads either;
//! [`to_json`] turns the result into JSON, named from the bundled [`schema`].
//!
//! ```no_run
//! let bytes = std::fs::read("prefabs/collections/pet/boot_basic.binfab").unwrap();
//! let prefab = trove_binfab::parse(&bytes).unwrap();
//! let json = trove_binfab::to_json(&prefab, &trove_binfab::Options::named("prefabs/collections/pet/boot_basic.binfab"));
//! println!("{}", serde_json::to_string_pretty(&json).unwrap());
//! ```

#[cfg(feature = "archive")]
pub mod archive;
pub mod build;
pub mod encode;
mod error;
pub mod json;
pub mod prefab;
pub mod schema;
pub mod wire;

pub use build::{from_json, from_yaml};
pub use encode::encode;
pub use error::Error;
pub use json::{Options, to_json};
pub use prefab::to_prefab;

/// A parsed `.binfab`.
pub enum Binfab {
    /// An entity prefab: its type id and `(component id, object)` records in file order.
    Entity { type_id: i128, components: Vec<(i128, wire::V)> },
    /// One bare object (data tables: recipes, skins, meta, ...).
    Object(wire::V),
}

/// Parse with a generous default step budget.
pub fn parse(data: &[u8]) -> Result<Binfab, Error> {
    parse_with_budget(data, 50_000_000)
}

/// Parse, giving up with [`Error::TooComplex`] after `budget` search steps.
pub fn parse_with_budget(data: &[u8], budget: u64) -> Result<Binfab, Error> {
    match wire::parse(data, wire::sections::table(), budget) {
        wire::Outcome::Parsed(wire::Prefab::Entity { type_id, components }) => {
            Ok(Binfab::Entity { type_id, components })
        }
        wire::Outcome::Parsed(wire::Prefab::Object(v)) => Ok(Binfab::Object(v)),
        wire::Outcome::NoReading => Err(Error::NotBinfab),
        wire::Outcome::Abort => Err(Error::TooComplex),
    }
}
