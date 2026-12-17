#[derive(ah_id::Id)]
#[ah_id(deref)]
struct Id(u32);

fn require<T: std::ops::DerefMut>() {}

fn main() {
    require::<Id>();
}
