#[derive(ah_id::Id)]
#[ah_id(as_ref, display, parse)]
struct Id<T>(T)
where
    T: Eq;

fn main() -> Result<(), std::num::ParseIntError> {
    let id: Id<u16> = "42".parse()?;
    let _ = id.to_string();
    // Shared access must not inherit the bounds of display or parse.
    let _: &[u8; 2] = Id([1, 2]).as_ref();
    Ok(())
}
