use std::fmt;

#[derive(ah_id::Id)]
#[ah_id(as_ref)]
struct Id(u32);

impl Id {
    fn new(value: u32) -> Self {
        Self(value)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "id-{}", self.as_ref())
    }
}

fn main() {
    let _ = Id::new(42).to_string();
}
