#[derive(ah_id::Id)]
#[ah_id(display)]
#[ah_id(parse, as_ref)]
struct Id(u32);

fn main() -> Result<(), std::num::ParseIntError> {
    let id: Id = "42".parse()?;
    let _: &u32 = id.as_ref();
    let _ = id.to_string();
    Ok(())
}
