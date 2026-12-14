//! Which participants keep their lifts.

use osl_domain::{AthleteStatus, DisqualifiedFor};

/// Competed, or disqualified for a bombed movement only.
/// Expects the participant aliased as `cp`.
pub const KEEPS_LIFTS: &str = "(cp.status = 'competed' \
     OR (cp.status = 'disqualified' AND cp.disqualified_for = 'bombed'))";

/// Competed, or disqualified for a bombed movement only.
#[must_use]
pub const fn keeps_lifts(status: AthleteStatus, cause: Option<DisqualifiedFor>) -> bool {
    match status {
        AthleteStatus::Competed => true,
        AthleteStatus::Disqualified => matches!(cause, Some(DisqualifiedFor::Bombed)),
        AthleteStatus::NoShow => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bombed_movement_keeps_the_other_lifts() {
        assert!(keeps_lifts(AthleteStatus::Competed, None));
        assert!(keeps_lifts(
            AthleteStatus::Disqualified,
            Some(DisqualifiedFor::Bombed)
        ));

        assert!(!keeps_lifts(
            AthleteStatus::Disqualified,
            Some(DisqualifiedFor::Bodyweight)
        ));
        assert!(!keeps_lifts(
            AthleteStatus::Disqualified,
            Some(DisqualifiedFor::Conduct)
        ));
        assert!(!keeps_lifts(AthleteStatus::Disqualified, None));
        assert!(!keeps_lifts(AthleteStatus::NoShow, None));
    }
}
