#[derive(ah_id::Id)]
#[id(parse)]
struct Id(u32);

fn require<T: std::fmt::Display>() {}

fn main() {
    require::<Id>();
}
