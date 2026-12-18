/// Identifies one [mount](crate::Mount) across reloads.
///
/// Use [`Self::new`] for a new mount. When restoring a mount, parse its saved
/// ID with `str::parse` or `try_from`. Both reject invalid input.
#[derive(ah_id::Id, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[ah_id(generate, display, parse)]
pub struct MountId(ah_id::NanoId);
