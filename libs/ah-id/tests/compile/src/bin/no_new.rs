struct Value;

impl ah_id::Generate for Value {
    fn generate() -> Self {
        Self
    }
}

#[derive(ah_id::Id)]
#[ah_id(as_ref)]
struct Id(Value);

fn main() {
    let _ = Id::new();
}
