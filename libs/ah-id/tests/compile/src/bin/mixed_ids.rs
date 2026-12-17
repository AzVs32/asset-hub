#[derive(ah_id::Id)]
#[ah_id(parse)]
struct AssetId(u32);

#[derive(ah_id::Id)]
#[ah_id(parse)]
struct MountId(u32);

fn main() {
    let _: AssetId = MountId(42);
}
