use std::collections::BTreeMap;

use chrono::NaiveDate;
use osl_domain::{
    Age, AthleteStatus, CompetitionStatus, CountryCode, Edition, Gender, Movement, WeightClassSlug,
    category_label, display_name,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct CanonicalFormat {
    pub sources: Vec<String>,
    pub competition: CompetitionData,
    pub movements: Vec<Movement>,
    pub categories: Vec<CategoryData>,
}

impl CanonicalFormat {
    /// Shorter events may rank by published RIS when the whole meet has no weight classes.
    #[must_use]
    pub fn uses_reported_ris(&self) -> bool {
        !self.movements.is_empty()
            && self.movements != Movement::ALL
            && self.competition.rank_by == Some(osl_domain::RankBy::Ris)
            && self
                .categories
                .iter()
                .all(|category| category.bounds() == (None, None))
    }

    #[must_use]
    pub fn division_rank_by(&self, category: &CategoryData) -> Option<osl_domain::RankBy> {
        category
            .division
            .as_ref()
            .and_then(|division| self.competition.divisions.get(division))
            .copied()
    }

    #[must_use]
    pub fn rank_by_for(&self, category: &CategoryData) -> Option<osl_domain::RankBy> {
        self.division_rank_by(category).or(self.competition.rank_by)
    }

    #[must_use]
    pub fn placing_rule(&self, category: &CategoryData) -> osl_domain::RankBy {
        self.rank_by_for(category).unwrap_or_else(|| {
            if category.bounds() == (None, None) {
                osl_domain::RankBy::Ris
            } else {
                osl_domain::RankBy::Total
            }
        })
    }

    #[must_use]
    pub fn can_be_placed(&self, category: &CategoryData, athlete: &AthleteData) -> bool {
        athlete.status == AthleteStatus::Competed
            && match self.placing_rule(category) {
                osl_domain::RankBy::Total => athlete.total.is_some(),
                osl_domain::RankBy::Ris => {
                    athlete.reported_ris.is_some()
                        || (self.movements == Movement::ALL
                            && athlete.total.is_some()
                            && athlete.bodyweight.is_some())
                }
            }
    }
}

#[derive(Debug, Clone)]
pub struct CompetitionData {
    pub name: String,
    pub series: Option<String>,
    pub slug: String,
    pub federation: FederationData,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub city: Option<String>,
    pub venue: Option<String>,
    pub region: Option<String>,
    pub country: CountryCode,
    pub status: Option<CompetitionStatus>,
    pub rank_by: Option<osl_domain::RankBy>,
    pub divisions: BTreeMap<String, osl_domain::RankBy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FederationData {
    pub name: String,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abbreviation: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<CountryCode>,
}

#[derive(Debug, Clone)]
pub struct CategoryData {
    pub division: Option<String>,
    pub gender: Gender,
    pub weight_class_slug: Option<WeightClassSlug>,
    pub weight_class_min: Option<Decimal>,
    pub weight_class_max: Option<Decimal>,
    pub athletes: Vec<AthleteData>,
}

impl CategoryData {
    #[must_use]
    pub fn bounds(&self) -> (Option<Decimal>, Option<Decimal>) {
        self.weight_class_slug.as_ref().map_or(
            (self.weight_class_min, self.weight_class_max),
            WeightClassSlug::bounds,
        )
    }

    #[must_use]
    pub fn label(&self) -> String {
        let (min, max) = self.bounds();
        category_label(self.division.as_deref(), self.gender, min, max)
    }
}

#[derive(Debug, Clone)]
pub struct AthleteData {
    pub first_name: String,
    pub last_name: String,
    pub native_name: Option<String>,
    pub disambiguation: Option<i16>,
    pub gender: Gender,
    pub country: Option<CountryCode>,
    pub bodyweight: Option<Decimal>,
    pub bodyweight_source: Option<BodyweightSource>,
    pub age: Option<Age>,
    pub reported_ris: Option<Decimal>,
    pub reported_ris_edition: Option<Edition>,
    pub total: Option<Decimal>,
    pub place: Option<i16>,
    pub status: AthleteStatus,
    pub status_reason: Option<String>,
    pub lifts: Vec<LiftData>,
}

impl AthleteData {
    #[must_use]
    pub fn display_name(&self) -> String {
        display_name(&self.first_name, &self.last_name)
    }

    #[must_use]
    pub fn bodyweight_source(&self) -> Option<BodyweightSource> {
        self.bodyweight_source
            .or_else(|| self.bodyweight.map(|_| BodyweightSource::Reported))
    }

    /// Sum the event's successful bests only when every movement is present.
    #[must_use]
    pub fn total_from_lifts(&self, movements: &[Movement]) -> Option<Decimal> {
        if self.status != AthleteStatus::Competed || movements.is_empty() {
            return None;
        }
        movements.iter().try_fold(Decimal::ZERO, |total, movement| {
            self.lifts
                .iter()
                .find(|lift| lift.movement == *movement)
                .and_then(LiftData::best)
                .map(|best| total + best)
        })
    }

    pub fn validate_total(&self, movements: &[Movement]) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        let mut known = Decimal::ZERO;
        for lift in &self.lifts {
            if !movements.contains(&lift.movement) {
                return Err(format!("{} is not in the event", lift.movement));
            }
            if !seen.insert(lift.movement) {
                return Err(format!("duplicate {} result", lift.movement));
            }
            lift.validate_evidence()?;
            if self.status == AthleteStatus::Competed {
                known += lift
                    .best()
                    .ok_or_else(|| format!("no successful {} result", lift.movement))?;
            }
        }
        let complete = self.total_from_lifts(movements);
        match self.total {
            Some(total) => {
                if total < Decimal::ZERO {
                    return Err("TotalKg cannot be negative".into());
                }
                if self.status != AthleteStatus::Competed || self.status_reason.is_some() {
                    return Err("TotalKg requires a competed result without a status reason".into());
                }
                if movements.is_empty() {
                    return Err("TotalKg requires an event".into());
                }
                if total < known || complete.is_some_and(|sum| sum != total) {
                    return Err(format!(
                        "TotalKg {total} contradicts the {}lift sum {known}",
                        if complete.is_some() {
                            "complete "
                        } else {
                            "known "
                        }
                    ));
                }
            }
            None if complete.is_some() => {
                return Err(
                    "TotalKg is missing for a complete breakdown; run `osl-import prepare`".into(),
                );
            }
            None => {}
        }
        Ok(())
    }

    pub fn complete_total(&self) -> Result<Decimal, String> {
        self.validate_total(&Movement::ALL)?;
        let total = self
            .total
            .ok_or("TotalKg is missing; run `osl-import prepare` when all lifts are available")?;
        if total <= Decimal::ZERO {
            return Err("RIS requires a positive TotalKg".into());
        }
        Ok(total)
    }

    /// Reject inconsistent evidence and explain when a published score cannot be checked.
    pub fn validate_score_source(&self, movements: &[Movement]) -> Result<Option<String>, String> {
        self.validate_total(movements)?;
        if self.bodyweight_source.is_some() && self.bodyweight.is_none() {
            return Err("BodyweightSource requires BodyweightKg".into());
        }
        if self.reported_ris_edition.is_some() && self.reported_ris.is_none() {
            return Err("ReportedRisEdition requires ReportedRis".into());
        }
        if self.bodyweight_source != Some(BodyweightSource::Recovered) {
            let (Some(bodyweight), Some(reported_ris)) = (self.bodyweight, self.reported_ris)
            else {
                return Ok(None);
            };
            let Some(edition) = self.reported_ris_edition else {
                return Ok(Some(
                    "ReportedRis is unverified: its formula edition is unknown; supply ReportedRisEdition when established by the source".into(),
                ));
            };
            let gender = self.gender;
            let total = match self.complete_total() {
                Ok(total) if movements == Movement::ALL && gender != Gender::Mx => total,
                _ => return Ok(Some(
                    "ReportedRis is unverified: comparison requires a complete, competed four-movement result and an M or F scoring formula".into(),
                )),
            };
            let computed = osl_domain::ris::compute(bodyweight, total, gender, edition);
            if computed != reported_ris.round_dp(2) {
                return Err(format!(
                    "ReportedRis {reported_ris} contradicts BodyweightKg and the complete total: edition {} gives {computed}",
                    edition.year()
                ));
            }
            return Ok(None);
        }
        let bodyweight = self.bodyweight.ok_or("recovered bodyweight is missing")?;
        let ris = self
            .reported_ris
            .ok_or("recovered bodyweight requires ReportedRis")?;
        let edition = self
            .reported_ris_edition
            .ok_or("recovered bodyweight requires ReportedRisEdition")?;
        if bodyweight <= Decimal::ZERO || ris <= Decimal::ZERO {
            return Err("recovered bodyweight and ReportedRis must be positive".into());
        }
        if self.status != AthleteStatus::Competed || movements != Movement::ALL {
            return Err(
                "recovered bodyweight requires a competed four-movement performance".into(),
            );
        }
        let total = self.complete_total()?;
        let computed = osl_domain::ris::compute(bodyweight, total, self.gender, edition);
        if computed != ris.round_dp(2) {
            return Err(format!(
                "recovered bodyweight reproduces RIS {computed} under edition {}, but the source reports {ris}",
                edition.year()
            ));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyweightSource {
    Reported,
    Recovered,
}

impl BodyweightSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reported => "reported",
            Self::Recovered => "recovered",
        }
    }
}

impl std::str::FromStr for BodyweightSource {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "reported" => Ok(Self::Reported),
            "recovered" => Ok(Self::Recovered),
            _ => Err(format!(
                "unknown BodyweightSource '{value}', expected reported or recovered"
            )),
        }
    }
}

impl LiftData {
    pub fn validate_evidence(&self) -> Result<(), String> {
        if self.best_lift.is_some_and(|weight| weight < Decimal::ZERO)
            || self
                .attempts
                .iter()
                .flatten()
                .any(|attempt| attempt.weight < Decimal::ZERO)
        {
            return Err(format!("negative {} lift", self.movement));
        }
        if let Some(attempts) = &self.attempts {
            let mut numbers = std::collections::HashSet::new();
            if attempts.is_empty()
                || attempts.iter().any(|attempt| {
                    !(1..=super::entries::ATTEMPTS_PER_MOVEMENT).contains(&attempt.attempt_number)
                        || !numbers.insert(attempt.attempt_number)
                })
            {
                return Err(format!(
                    "{} attempts must have distinct numbers from 1 to 3",
                    self.movement
                ));
            }
            if let Some(stated) = self.best_lift
                && self.best() != Some(stated)
            {
                return Err(format!(
                    "best {} contradicts successful attempts",
                    self.movement
                ));
            }
        }
        Ok(())
    }

    pub fn validated_best(&self) -> Result<Decimal, String> {
        self.validate_evidence()?;
        self.best()
            .ok_or_else(|| format!("no successful {} result", self.movement))
    }

    /// What the competition page shows for the movement, and what the importer
    /// stores as `max_weight`. Derived whenever the attempts are known, so the
    /// column can never contradict them.
    #[must_use]
    pub fn best(&self) -> Option<Decimal> {
        self.attempts.as_ref().map_or(self.best_lift, |attempts| {
            attempts
                .iter()
                .filter(|attempt| attempt.is_successful)
                .map(|attempt| attempt.weight)
                .max()
        })
    }
}

#[derive(Debug, Clone)]
pub struct LiftData {
    pub movement: Movement,
    pub attempts: Option<Vec<AttemptData>>,
    pub best_lift: Option<Decimal>,
}

#[derive(Debug, Clone)]
pub struct AttemptData {
    pub attempt_number: i16,
    pub weight: Decimal,
    pub is_successful: bool,
}
