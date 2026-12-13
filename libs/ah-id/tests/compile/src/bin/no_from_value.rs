#[derive(ah_id::Id)]
#[id(parse)]
struct Id(u32);

fn require<T: From<u32>>() {}

fn main() {
    require::<Id>();
}
