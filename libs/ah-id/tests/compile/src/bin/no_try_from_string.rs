#[derive(ah_id::Id)]
#[id(display)]
struct Id(u32);

fn require<T: TryFrom<String>>() {}

fn main() {
    require::<Id>();
}
