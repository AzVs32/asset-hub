#[derive(ah_id::Id)]
#[ah_id(display)]
struct Id(u32);

fn require<T: for<'a> TryFrom<&'a str>>() {}

fn main() {
    require::<Id>();
}
