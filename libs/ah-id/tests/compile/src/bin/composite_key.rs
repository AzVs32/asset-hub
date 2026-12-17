struct Key {
    order: u64,
    line: u32,
}

#[derive(ah_id::Id)]
#[ah_id(as_ref)]
struct LineId(Key);

fn main() {
    let id = LineId(Key { order: 42, line: 1 });
    let key: &Key = id.as_ref();
    let _: (u64, u32) = (key.order, key.line);
}
