#![deny(deprecated)]

#[derive(ah_id::Id)]
#[id(other = "struct")]
#[ah_id(as_ref)]
#[id]
struct Id(#[id] u32);

fn main() {
    let _: &u32 = Id(42).as_ref();
}
