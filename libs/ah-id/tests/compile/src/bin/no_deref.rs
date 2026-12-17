#[derive(ah_id::Id)]
#[ah_id(as_ref)]
struct Id(u32);

fn require<T: std::ops::Deref<Target = u32>>() {}

fn main() {
    require::<Id>();
}
