mod domain {
    #[derive(ah_id::Id)]
    #[ah_id(parse)]
    pub struct Id(u32);
}

fn main() {
    let _ = domain::Id(42);
}
