use serde::{Deserialize, Serialize};

use crate::AthleteStatus;

/// Why an athlete was disqualified; `None` when unknown.
/// Only `Bombed` keeps their other lifts.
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

/// Competed, or disqualified for a bombed movement only.
#[must_use]
pub const fn keeps_lifts(status: AthleteStatus, cause: Option<DisqualifiedFor>) -> bool {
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
        assert!(
            !keeps_lifts(AthleteStatus::Disqualified, None),
            "an unrecorded cause leaves nothing"
        );
        assert!(!keeps_lifts(AthleteStatus::NoShow, None));
    }
}
