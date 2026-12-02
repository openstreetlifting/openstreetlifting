use std::collections::HashSet;

use osl_domain::{AthleteStatus, CompetitionStatus, Movement, Place, RankBy};
use rust_decimal::Decimal;

use super::models::{AthleteData, CanonicalFormat, CategoryData};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PlaceError {
    #[error("Athlete '{athlete}' is {status} and cannot have a Place")]
    NotCompeted {
        athlete: String,
        status: &'static str,
    },
    #[error("Category '{contest}': '{athlete}' has a result but no Place")]
    Missing { contest: String, athlete: String },
    #[error(
        "Category '{contest}': places must start at 1 and skip after a tie (1, 2, 2, 4), but {place} comes after {}",
        previous.map_or_else(|| "nothing".to_string(), |p| p.to_string())
    )]
    Sequence {
        contest: String,
        place: Place,
        previous: Option<Place>,
    },
    #[error(
        "Category '{contest}': '{above}' is placed {above_place} with {metric} {above_value}, \
         '{below}' is placed {below_place} with {below_value}. Contact the organiser, \
         or add a competition.place_exceptions entry with the reason"
    )]
    Contradiction {
        contest: String,
        metric: &'static str,
        above: String,
        above_place: Place,
        above_value: Decimal,
        below: String,
        below_place: Place,
        below_value: Decimal,
    },
    #[error("rank_by = \"score\" needs competition.score_name naming the organiser's score")]
    ScoreNameMissing,
    #[error("competition.score_name is set but no contest ranks by score")]
    ScoreNameUnused,
    #[error("Athlete '{athlete}' has a ReportedScore in a contest that does not rank by score")]
    ScoreOutsideScoreContest { athlete: String },
    #[error("Place exception for '{athlete}' needs a reason")]
    ExceptionWithoutReason { athlete: String },
    #[error("Place exception for '{athlete}' matches no contradiction; remove it")]
    UnusedException { athlete: String },
}

impl PlaceError {
    fn is_in(&self, name: &str) -> bool {
        matches!(self, Self::Contradiction { contest, .. } if contest == name)
    }

    fn involves(&self, name: &str) -> bool {
        matches!(self, Self::Contradiction { above, below, .. } if above == name || below == name)
    }
}

pub fn check_contest(
    canonical: &CanonicalFormat,
    category: &CategoryData,
) -> Result<(), PlaceError> {
    let rank_by = canonical.rank_by_for(category);
    check_status(category)?;
    if is_completed(canonical) {
        check_completeness(canonical, category, rank_by)?;
    }
    let placed = placed(category);
    check_sequence(category, &placed)?;
    let excused = excused(canonical, &category.label());
    contradictions(category, rank_by, &placed)
        .into_iter()
        .find(|contradiction| !excused.iter().any(|name| contradiction.involves(name)))
        .map_or(Ok(()), Err)
}

pub fn check_score(canonical: &CanonicalFormat) -> Result<(), PlaceError> {
    let scored = |category: &&CategoryData| canonical.rank_by_for(category) == RankBy::Score;
    let named = canonical
        .competition
        .score_name
        .as_deref()
        .is_some_and(|name| !name.trim().is_empty());
    match (canonical.categories.iter().any(|c| scored(&c)), named) {
        (true, false) => return Err(PlaceError::ScoreNameMissing),
        (false, true) => return Err(PlaceError::ScoreNameUnused),
        _ => {}
    }
    canonical
        .categories
        .iter()
        .filter(|category| !scored(category))
        .flat_map(|category| &category.athletes)
        .find(|athlete| athlete.reported_score.is_some())
        .map_or(Ok(()), |athlete| {
            Err(PlaceError::ScoreOutsideScoreContest {
                athlete: athlete.display_name(),
            })
        })
}

pub fn check_exceptions(canonical: &CanonicalFormat) -> Result<(), PlaceError> {
    let exceptions = &canonical.competition.place_exceptions;
    if let Some(exception) = exceptions.iter().find(|e| e.reason.trim().is_empty()) {
        return Err(PlaceError::ExceptionWithoutReason {
            athlete: exception.athlete.clone(),
        });
    }
    let contradictions: Vec<PlaceError> = canonical
        .categories
        .iter()
        .flat_map(|category| {
            contradictions(category, canonical.rank_by_for(category), &placed(category))
        })
        .collect();
    exceptions
        .iter()
        .find(|exception| {
            !contradictions
                .iter()
                .any(|c| c.is_in(&exception.contest) && c.involves(&exception.athlete))
        })
        .map_or(Ok(()), |exception| {
            Err(PlaceError::UnusedException {
                athlete: exception.athlete.clone(),
            })
        })
}

#[must_use]
pub fn has_result(athlete: &AthleteData, rank_by: RankBy, movements: &[Movement]) -> bool {
    athlete.status == AthleteStatus::Competed
        && match rank_by {
            RankBy::Total => athlete.total.is_some(),
            RankBy::Ris => {
                athlete.reported_ris.is_some()
                    || (movements == Movement::ALL
                        && athlete.total.is_some()
                        && athlete.bodyweight.is_some())
            }
            RankBy::Score => athlete.reported_score.is_some() || athlete.total.is_some(),
        }
}

const fn is_completed(canonical: &CanonicalFormat) -> bool {
    matches!(
        canonical.competition.status,
        None | Some(CompetitionStatus::Completed)
    )
}

fn excused<'a>(canonical: &'a CanonicalFormat, contest: &str) -> HashSet<&'a str> {
    canonical
        .competition
        .place_exceptions
        .iter()
        .filter(|exception| exception.contest == contest)
        .map(|exception| exception.athlete.as_str())
        .collect()
}

fn check_status(category: &CategoryData) -> Result<(), PlaceError> {
    category
        .athletes
        .iter()
        .find(|athlete| athlete.place.is_some() && athlete.status != AthleteStatus::Competed)
        .map_or(Ok(()), |athlete| {
            Err(PlaceError::NotCompeted {
                athlete: athlete.display_name(),
                status: athlete.status.as_str(),
            })
        })
}

fn check_completeness(
    canonical: &CanonicalFormat,
    category: &CategoryData,
    rank_by: RankBy,
) -> Result<(), PlaceError> {
    category
        .athletes
        .iter()
        .find(|athlete| {
            athlete.place.is_none() && has_result(athlete, rank_by, &canonical.movements)
        })
        .map_or(Ok(()), |athlete| {
            Err(PlaceError::Missing {
                contest: category.label(),
                athlete: athlete.display_name(),
            })
        })
}

fn placed(category: &CategoryData) -> Vec<(Place, &AthleteData)> {
    let mut placed: Vec<_> = category
        .athletes
        .iter()
        .filter_map(|athlete| athlete.place.map(|place| (place, athlete)))
        .collect();
    placed.sort_by_key(|(place, _)| *place);
    placed
}

fn check_sequence(
    category: &CategoryData,
    placed: &[(Place, &AthleteData)],
) -> Result<(), PlaceError> {
    let mut previous = None;
    for (index, (place, _)) in placed.iter().enumerate() {
        let follows = usize::from(place.get()) == index + 1 || previous == Some(*place);
        if !follows {
            return Err(PlaceError::Sequence {
                contest: category.label(),
                place: *place,
                previous,
            });
        }
        previous = Some(*place);
    }
    Ok(())
}

fn contradictions(
    category: &CategoryData,
    rank_by: RankBy,
    placed: &[(Place, &AthleteData)],
) -> Vec<PlaceError> {
    let (metric, value): (&'static str, fn(&AthleteData) -> Option<Decimal>) = match rank_by {
        RankBy::Total => ("TotalKg", |athlete| athlete.total),
        RankBy::Ris => ("ReportedRis", |athlete| athlete.reported_ris),
        RankBy::Score => ("ReportedScore", |athlete| athlete.reported_score),
    };
    let scored: Vec<_> = placed
        .iter()
        .filter_map(|(place, athlete)| value(athlete).map(|value| (*place, value, *athlete)))
        .collect();
    scored
        .iter()
        .enumerate()
        .flat_map(|(index, above)| scored[index + 1..].iter().map(move |below| (above, below)))
        .filter_map(
            |((above_place, above_value, above), (below_place, below_value, below))| {
                let broken = if above_place == below_place {
                    above_value != below_value
                } else {
                    above_value < below_value
                };
                broken.then(|| PlaceError::Contradiction {
                    contest: category.label(),
                    metric,
                    above: above.display_name(),
                    above_place: *above_place,
                    above_value: *above_value,
                    below: below.display_name(),
                    below_place: *below_place,
                    below_value: *below_value,
                })
            },
        )
        .collect()
}
