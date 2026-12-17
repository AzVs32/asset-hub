#[derive(ah_id::Id)]
#[ah_id(parse)]
struct Id(u32);

fn require<T: Default>() {}

fn main() {
    require::<Id>();
}
