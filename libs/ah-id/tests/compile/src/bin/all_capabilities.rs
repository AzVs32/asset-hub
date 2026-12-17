use ah_id::Generate;
use std::{fmt, num::ParseIntError, str::FromStr};

struct Value(u32);

impl Generate for Value {
    fn generate() -> Self {
        Self(42)
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for Value {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse().map(Self)
    }
}

#[derive(ah_id::Id)]
#[ah_id(generate, display, parse, as_ref, deref)]
struct Id(Value);

fn main() -> Result<(), ParseIntError> {
    let id = Id::new();
    let _: Id = Id::generate();
    let _: Id = id.to_string().parse()?;
    let _: Id = Id::try_from("42")?;
    let _: Id = Id::try_from(String::from("42"))?;
    let _: &Value = id.as_ref();
    let _: &Value = &id;
    Ok(())
}
