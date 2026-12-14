//! Which participants keep their lifts.

/// Competed, or disqualified for a bombed movement only.
/// Expects the participant aliased as `cp`.
pub const KEEPS_LIFTS: &str = "(cp.status = 'competed' \
     OR (cp.status = 'disqualified' AND cp.disqualified_for = 'bombed'))";
