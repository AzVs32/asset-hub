#[derive(ah_id::Id)]
#[ah_id(deref)]
struct Id(u32);

fn require<T: AsRef<u32>>() {}

fn main() {
    require::<Id>();
}
