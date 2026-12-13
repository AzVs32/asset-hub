#[derive(ah_id::Id)]
#[id(display)]
struct Id(u32);

fn require<T: std::str::FromStr>() {}

fn main() {
    require::<Id>();
}
