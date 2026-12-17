struct Value {
    text: String,
}

#[derive(ah_id::Id)]
#[ah_id(deref)]
struct Id(Value);

fn main() {
    let id = Id(Value {
        text: String::from("owned"),
    });
    let _: &str = id.text.as_str();
}
