mod domain {
    #[derive(ah_id::Id)]
    #[id(parse)]
    pub struct Id(u32);
}

fn main() {
    let _ = domain::Id(42);
}
