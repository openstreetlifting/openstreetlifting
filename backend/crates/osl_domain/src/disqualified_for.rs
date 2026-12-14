use serde::{Deserialize, Serialize};

use crate::AthleteStatus;

/// Why a disqualified athlete was disqualified: `bombed`, `bodyweight` or
/// `conduct`. Unknown when absent.
///
/// The cause decides what is left of the result. Bombing a movement ends the
/// total, but every other lift was judged valid, so it still ranks and can set
/// a record. Missing the weight class or a conduct ruling takes the whole
/// result out, and so does a cause nobody recorded: the archive does not
/// credit a lift it cannot vouch for.
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum DisqualifiedFor {
    // missed every attempt at one or more movements.
    Bombed,
    // missed the weight class at the weigh-in.
    Bodyweight,
    // unsporting behaviour or another ruling on the athlete, not on a lift.
    Conduct,
}

impl DisqualifiedFor {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Bombed => "bombed",
            Self::Bodyweight => "bodyweight",
            Self::Conduct => "conduct",
        }
    }
}

/// Whether an entry's successful lifts stand on single-movement boards and in
/// records: a competed entry, or one disqualified only for bombing a movement.
/// `osl_db`'s `LIFTS_STAND` states the same rule in SQL.
#[must_use]
pub const fn lifts_stand(status: AthleteStatus, cause: Option<DisqualifiedFor>) -> bool {
    match status {
        AthleteStatus::Competed => true,
        AthleteStatus::Disqualified => matches!(cause, Some(DisqualifiedFor::Bombed)),
        AthleteStatus::NoShow => false,
    }
}

impl std::fmt::Display for DisqualifiedFor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl std::str::FromStr for DisqualifiedFor {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "bombed" => Ok(Self::Bombed),
            "bodyweight" => Ok(Self::Bodyweight),
            "conduct" => Ok(Self::Conduct),
            other => Err(format!(
                "unknown disqualification cause: {other} (expected bombed, bodyweight or conduct)"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bombed_movement_leaves_the_other_lifts_standing() {
        assert!(lifts_stand(AthleteStatus::Competed, None));
        assert!(lifts_stand(
            AthleteStatus::Disqualified,
            Some(DisqualifiedFor::Bombed)
        ));

        assert!(!lifts_stand(
            AthleteStatus::Disqualified,
            Some(DisqualifiedFor::Bodyweight)
        ));
        assert!(!lifts_stand(
            AthleteStatus::Disqualified,
            Some(DisqualifiedFor::Conduct)
        ));
        assert!(
            !lifts_stand(AthleteStatus::Disqualified, None),
            "an unrecorded cause leaves nothing"
        );
        assert!(!lifts_stand(AthleteStatus::NoShow, None));
    }
}
