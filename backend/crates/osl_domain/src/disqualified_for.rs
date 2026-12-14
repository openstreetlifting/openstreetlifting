use serde::{Deserialize, Serialize};

/// Why an athlete was disqualified.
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
