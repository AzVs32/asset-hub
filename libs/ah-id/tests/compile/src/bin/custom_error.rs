use std::str::FromStr;

struct Value;
struct InvalidValue;

impl FromStr for Value {
    type Err = InvalidValue;

    fn from_str(_: &str) -> Result<Self, Self::Err> {
        Err(InvalidValue)
    }
}

#[derive(ah_id::Id)]
#[ah_id(parse)]
struct Id(Value);

fn main() {
    let _: Result<Id, InvalidValue> = "bad".parse();
    let _: Result<Id, InvalidValue> = Id::try_from("bad");
    let _: Result<Id, InvalidValue> = Id::try_from(String::from("bad"));
}
