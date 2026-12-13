#[derive(ah_id::Id)]
#[id(deref)]
struct Id(u32);

fn require<T: std::ops::DerefMut>() {}

fn main() {
    require::<Id>();
}
