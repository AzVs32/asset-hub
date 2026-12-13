struct Opaque;

#[derive(ah_id::Id)]
#[id(as_ref)]
struct Id(Opaque);

fn main() {
    let _: &Opaque = Id(Opaque).as_ref();
}
