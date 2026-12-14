//! Which results count, shared by every board and record so they cannot drift.

/// Whether a participant's successful lifts stand on single-movement boards
/// and in records. A competed result does. A disqualified one does only when
/// the athlete bombed a movement: the other lifts were judged valid. Missing
/// the weight class, a conduct ruling or an unrecorded cause leaves nothing.
///
/// A total or RIS needs a competed result on top of this, since a
/// disqualification always ends the total.
///
/// Expects the participant aliased as `cp`.
pub const LIFTS_STAND: &str = "(cp.status = 'competed' \
     OR (cp.status = 'disqualified' AND cp.disqualified_for = 'bombed'))";
