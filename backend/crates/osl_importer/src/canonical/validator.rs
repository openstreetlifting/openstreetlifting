use super::models::CanonicalFormat;
use crate::{ImporterError, Result};
use osl_domain::{
    AthleteStatus, CompetitionStatus, NormalizedAthleteName, check_name, check_native_name, slugify,
};
use rust_decimal::Decimal;
use std::collections::{HashMap, HashSet};
use tracing::warn;

const SERIES_SEPARATOR: char = '-';

pub struct CanonicalValidator;

impl CanonicalValidator {
    pub fn validate_countries<'a>(
        competitions: impl IntoIterator<Item = &'a CanonicalFormat>,
    ) -> Result<()> {
        let mut known = HashMap::new();
        for canonical in competitions {
            for category in &canonical.categories {
                for athlete in &category.athletes {
                    let Some(country) = athlete.country else {
                        continue;
                    };
                    let key = (
                        NormalizedAthleteName::new(&athlete.first_name, &athlete.last_name)
                            .match_name(),
                        athlete.gender,
                        athlete.disambiguation,
                    );
                    if let Some(previous) = known.insert(key, country)
                        && previous != country
                    {
                        return Err(ImporterError::ValidationError(format!(
                            "Athlete '{}': conflicting countries {previous} and {country}; correct the source data or use Disambiguation for different people",
                            athlete.display_name()
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn validate(canonical: &CanonicalFormat) -> Result<ValidationReport> {
        Self::validate_countries(std::slice::from_ref(canonical))?;
        let mut report = ValidationReport::default();

        if canonical.sources.is_empty()
            || canonical
                .sources
                .iter()
                .any(|source| source.trim().is_empty())
        {
            report
                .errors
                .push("sources must contain at least one reference and no empty references".into());
        }

        if canonical.competition.name.is_empty() {
            report
                .errors
                .push("Competition name is required".to_string());
        }
        if canonical.competition.slug.is_empty() {
            report
                .errors
                .push("Competition slug is required".to_string());
        }
        if let Some(series) = &canonical.competition.series
            && series.split(SERIES_SEPARATOR).any(|part| {
                part.is_empty()
                    || !part
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            })
        {
            report.errors.push(
                "Competition series must contain lowercase ASCII letters or digits separated by single hyphens".into(),
            );
        }
        if canonical.competition.end_date < canonical.competition.start_date {
            report
                .errors
                .push("Competition end_date must be >= start_date".to_string());
        }

        if canonical.competition.federation.name.is_empty() {
            report
                .errors
                .push("Federation name is required".to_string());
        } else if slugify(&canonical.competition.federation.name).is_empty() {
            // The name becomes the directory the competition lives in, so one that
            // slugifies to nothing would collapse that level of the path away.
            report.errors.push(format!(
                "Federation name '{}' has no letter or digit to name its directory",
                canonical.competition.federation.name
            ));
        }

        if canonical
            .competition
            .venue
            .as_ref()
            .is_some_and(|venue| venue.trim().is_empty())
        {
            report
                .errors
                .push("Omit venue when it is unknown; an empty venue is invalid".into());
        }
        if canonical.competition.city.is_none() {
            report.warnings.push(format!(
                "Competition '{}': city is not specified",
                canonical.competition.slug
            ));
        }

        Self::check_announcement(canonical, &mut report);
        Self::check_divisions(canonical, &mut report);
        Self::check_athletes(canonical, &mut report);
        Self::check_athlete_names(canonical, &mut report);
        Self::check_athlete_identities(canonical, &mut report);
        Self::check_places(canonical, &mut report);

        if report.errors.is_empty() {
            Ok(report)
        } else {
            // One problem per line: a competition can fail a dozen checks at once,
            // and a single joined line is unreadable at exactly that moment.
            Err(ImporterError::ValidationError(format!(
                "{} problem(s)\n    {}",
                report.errors.len(),
                report.errors.join("\n    ")
            )))
        }
    }

    /// A competition with no entries.csv is an announcement, and one with entries is a
    /// result. Letting the two drift apart would either hide results behind an
    /// upcoming status on re-import, or publish an empty competition as though
    /// it had been lifted.
    fn check_announcement(canonical: &CanonicalFormat, report: &mut ValidationReport) {
        let announced = canonical.competition.status == Some(CompetitionStatus::Upcoming);

        if canonical.categories.is_empty() {
            if !announced {
                report.errors.push(
                    "No entries.csv, so this is an announcement and needs status = \"upcoming\""
                        .to_string(),
                );
            }
            return;
        }

        if announced {
            report.errors.push(
                "entries.csv lists results, so status cannot be \"upcoming\". Move it to \
                 \"live\" for partial results or \"completed\" for final results in the same edit"
                    .to_string(),
            );
        }

        if canonical.movements.is_empty() {
            report
                .errors
                .push("entries.csv lists results, so event is required".to_string());
        }
    }

    /// A division tells two contests in one competition apart, so a file that names
    /// one for some entries and not others is claiming a contest nobody ran.
    /// Left alone it hands that phantom contest its own winner, which is the
    /// collapse this column exists to prevent, running the other way.
    fn check_divisions(canonical: &CanonicalFormat, report: &mut ValidationReport) {
        let named: Vec<&str> = canonical
            .categories
            .iter()
            .filter_map(|category| category.division.as_deref())
            .collect();

        if named.is_empty() {
            return;
        }

        let missing: Vec<String> = canonical
            .categories
            .iter()
            .filter(|category| category.division.is_none())
            .map(super::models::CategoryData::label)
            .collect();

        if !missing.is_empty() {
            report.errors.push(format!(
                "The competition names divisions ({}), so every entry needs one. Missing on: {}",
                named.join(", "),
                missing.join(", ")
            ));
        }

        let mut by_fold: HashMap<String, HashSet<&str>> = HashMap::new();
        for division in &named {
            by_fold
                .entry(division.trim().to_lowercase())
                .or_default()
                .insert(division);
        }

        for spellings in by_fold.values().filter(|s| s.len() > 1) {
            let mut spellings: Vec<&str> = spellings.iter().copied().collect();
            spellings.sort_unstable();
            report.errors.push(format!(
                "Divisions {} differ only in case or spacing, so they would import as \
                 separate contests. Pick one spelling",
                spellings
                    .iter()
                    .map(|s| format!("'{s}'"))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ));
        }
    }

    fn check_ris(canonical: &CanonicalFormat, report: &mut ValidationReport) {
        let published = canonical
            .categories
            .iter()
            .flat_map(|category| &category.athletes)
            .any(|athlete| athlete.reported_ris.is_some());
        let explicit_ris = canonical.competition.rank_by == Some(osl_domain::RankBy::Ris)
            || canonical
                .competition
                .divisions
                .values()
                .any(|rank_by| *rank_by == osl_domain::RankBy::Ris);
        if !canonical.is_full_event() {
            if explicit_ris {
                report.errors.push(
                    "rank_by = \"ris\" requires an MPDS event; RIS is only defined for all four lifts".into(),
                );
            }
            if published {
                report.errors.push(
                    "ReportedRis requires an MPDS event; RIS is only defined for all four lifts".into(),
                );
            }
            if canonical.competition.ris_edition.is_some() {
                report
                    .errors
                    .push("ris_edition requires an MPDS event".into());
            }
            return;
        }
        if let Some(year) = canonical.competition.ris_edition
            && osl_domain::Edition::from_year(year).is_none()
        {
            report
                .errors
                .push(format!("ris_edition {year} is not a known RIS edition"));
        }
        let ris_placed = canonical.categories.iter().any(|category| {
            canonical.placing_rule(category) == osl_domain::RankBy::Ris
                && category
                    .athletes
                    .iter()
                    .any(|athlete| athlete.place.is_some())
        });
        if (published || ris_placed) && canonical.competition.ris_edition.is_none() {
            report.errors.push(
                "competition.ris_edition is required: the year of the RIS formula the organiser used for published scores or RIS placings".into(),
            );
        }
    }

    #[expect(clippy::too_many_lines)]
    fn check_athletes(canonical: &CanonicalFormat, report: &mut ValidationReport) {
        for division in canonical.competition.divisions.keys() {
            if !canonical
                .categories
                .iter()
                .any(|category| category.division.as_ref() == Some(division))
            {
                report.errors.push(format!(
                    "competition.divisions.\"{division}\" matches no Division in the entries"
                ));
            }
        }
        Self::check_ris(canonical, report);
        for category in &canonical.categories {
            for athlete in &category.athletes {
                let label = athlete.display_name();
                if !matches!(
                    athlete.gender,
                    osl_domain::Gender::M | osl_domain::Gender::F
                ) {
                    report.errors.push(format!(
                        "Athlete '{label}': Sex must be M or F; mixed belongs in CategorySex"
                    ));
                    continue;
                }
                if category.gender != osl_domain::Gender::Mx && athlete.gender != category.gender {
                    report.errors.push(format!(
                        "Athlete '{label}': CategorySex must match Sex or be MX"
                    ));
                }

                match athlete.validate_score_source(&canonical.movements, canonical.ris_edition()) {
                    Err(reason) => report.errors.push(format!("Athlete '{label}': {reason}")),
                    Ok(Some(reason)) => {
                        report.warnings.push(format!("Athlete '{label}': {reason}"));
                    }
                    Ok(None) => {}
                }
                if athlete.status == AthleteStatus::Competed
                    && athlete.total.is_none()
                    && canonical.movements.iter().any(|movement| {
                        !athlete
                            .lifts
                            .iter()
                            .any(|lift| lift.movement == *movement && lift.best().is_some())
                    })
                {
                    report.warnings.push(format!(
                        "Competition '{}': athlete '{label}' has an incomplete event breakdown and no TotalKg; no total or calculated RIS is available",
                        canonical.competition.slug
                    ));
                }
                if canonical.is_full_event()
                    && athlete.bodyweight.is_none()
                    && athlete.reported_ris.is_none()
                {
                    report.warnings.push(format!(
                        "Competition '{}': athlete '{label}' has neither a bodyweight nor a published RIS score",
                        canonical.competition.slug
                    ));
                }

                if athlete.bodyweight.is_some_and(|w| w <= Decimal::ZERO) {
                    report.errors.push(format!(
                        "Athlete '{label}' has a bodyweight of zero or less"
                    ));
                }

                if athlete.reported_ris.is_some_and(|r| r < Decimal::ZERO) {
                    report
                        .errors
                        .push(format!("Athlete '{label}' has a negative ReportedRis"));
                }

                if athlete.lifts.is_empty() && athlete.total.is_none() {
                    report.warnings.push(format!(
                        "Competition '{}': athlete '{label}' has no lifts",
                        canonical.competition.slug
                    ));
                }

                if athlete.status == AthleteStatus::NoShow
                    && athlete
                        .reported_ris
                        .is_some_and(|score| score > Decimal::ZERO)
                {
                    report.errors.push(format!(
                        "Athlete '{label}': a no_show cannot have a positive ReportedRis"
                    ));
                }
                if athlete.status == AthleteStatus::NoShow && !athlete.lifts.is_empty() {
                    report.errors.push(format!(
                        "Athlete '{label}' is a no_show but has lifts. Someone who took an \
                         attempt competed, and is disqualified if the result does not stand"
                    ));
                }

                if athlete.status == AthleteStatus::Competed {
                    // A movement is bombed when every attempt at it failed, which
                    // ends the athlete's competition. The file has to say so; the
                    // importer never infers a status the source did not state.
                    let bombed: Vec<&str> = athlete
                        .lifts
                        .iter()
                        .filter(|lift| lift.best().is_none())
                        .map(|lift| lift.movement.as_str())
                        .collect();

                    if !bombed.is_empty() {
                        report.errors.push(format!(
                            "Athlete '{label}' missed every attempt at the {}, so their \
                             result does not stand. Mark them disqualified rather than \
                             leaving them as competed",
                            bombed.join(", the ")
                        ));
                    }
                }

                if athlete.status == AthleteStatus::Competed && athlete.status_reason.is_some() {
                    report.errors.push(format!(
                        "Athlete '{label}' competed but carries a status reason. A reason \
                         explains an outcome, so it belongs to a status that is not competed"
                    ));
                }

                if let Some(disambiguation) = athlete.disambiguation
                    && disambiguation < 1
                {
                    report.errors.push(format!(
                        "Athlete '{label}' has disambiguation {disambiguation}. It numbers \
                         people sharing a name, so it starts at 1"
                    ));
                }
            }
        }
    }

    /// A name is spelled once, by hand, in the file. Nothing downstream can
    /// repair capitals it never received, so a name that is not written the way
    /// it is read stops the import rather than entering the database wrong.
    fn check_athlete_names(canonical: &CanonicalFormat, report: &mut ValidationReport) {
        for category in &canonical.categories {
            for athlete in &category.athletes {
                if osl_domain::redaction::RedactedAthlete::from_match_key(
                    &crate::identity::match_key(&athlete.display_name()),
                )
                .is_some()
                    && athlete.native_name.is_some()
                {
                    report.errors.push(format!(
                        "{} cannot carry a NativeName",
                        athlete.display_name()
                    ));
                }
                let problems = check_name(&athlete.first_name, &athlete.last_name)
                    .into_iter()
                    .chain(
                        athlete
                            .native_name
                            .as_deref()
                            .map_or_default(check_native_name),
                    );

                for problem in problems {
                    report
                        .errors
                        .push(format!("Category '{}': {problem}", category.label()));
                }
            }
        }
    }

    fn check_places(canonical: &CanonicalFormat, report: &mut ValidationReport) {
        let live = canonical.competition.status == Some(CompetitionStatus::Live);
        let completed = matches!(
            canonical.competition.status,
            None | Some(CompetitionStatus::Completed)
        );

        for category in &canonical.categories {
            let label = category.label();
            let mut placed = Vec::new();
            let mut unplaced = 0;

            for athlete in &category.athletes {
                match (athlete.place, athlete.status) {
                    (Some(_), AthleteStatus::Competed) if live => {
                        report.errors.push(format!(
                            "Athlete '{}' has a Place while the competition is live. \
                             Fill places when the status moves to completed",
                            athlete.display_name()
                        ));
                    }
                    (Some(place), AthleteStatus::Competed) => placed.push((place, athlete)),
                    (Some(_), status) => report.errors.push(format!(
                        "Athlete '{}' is {} and cannot have a Place",
                        athlete.display_name(),
                        status.as_str()
                    )),
                    (None, _) if canonical.can_be_placed(category, athlete) => unplaced += 1,
                    (None, _) => {}
                }
            }

            if unplaced > 0 && completed {
                report.errors.push(format!(
                    "Category '{label}': {unplaced} athlete(s) with a result have no Place. \
                     A completed competition places everyone with a result"
                ));
            }
            if placed.is_empty() {
                continue;
            }

            placed.sort_by_key(|(place, _)| *place);
            for (index, (place, _)) in placed.iter().enumerate() {
                let previous = index.checked_sub(1).map(|i| placed[i].0);
                if usize::try_from(*place).ok() != Some(index + 1) && previous != Some(*place) {
                    report.errors.push(format!(
                        "Category '{label}': places must run 1, 2, 3 and skip after a tie \
                         (1, 2, 2, 4), but place {place} comes after {}",
                        previous.map_or_else(|| "nothing".into(), |p| p.to_string())
                    ));
                    break;
                }
            }

            let rule = canonical.placing_rule(category);
            for pair in placed.windows(2) {
                let [(above_place, above), (below_place, below)] = pair else {
                    continue;
                };
                let (above_value, below_value, metric) = match rule {
                    osl_domain::RankBy::Total => (above.total, below.total, "TotalKg"),
                    osl_domain::RankBy::Ris => {
                        (above.reported_ris, below.reported_ris, "ReportedRis")
                    }
                };
                let (Some(above_value), Some(below_value)) = (above_value, below_value) else {
                    continue;
                };
                let broken = if above_place == below_place {
                    above_value != below_value
                } else {
                    above_value < below_value
                };
                if !broken {
                    continue;
                }
                let problem = format!(
                    "Category '{label}': Place contradicts {metric}. '{}' is placed {above_place} \
                     with {above_value}, '{}' is placed {below_place} with {below_value}",
                    above.display_name(),
                    below.display_name()
                );
                match rule {
                    osl_domain::RankBy::Total => report.errors.push(problem),
                    osl_domain::RankBy::Ris => report.warnings.push(format!(
                        "{problem}. Keep it if the organiser announced it, and tell them"
                    )),
                }
            }
        }
    }

    /// Two entries that fold to one identity are either the same person, which
    /// is fine when they entered two categories, or two people who need a
    /// disambiguation number. Within a single category they can only be a
    /// duplicated row.
    fn check_athlete_identities(canonical: &CanonicalFormat, report: &mut ValidationReport) {
        let mut seen: HashMap<(String, osl_domain::Gender, Option<i16>), Vec<String>> =
            HashMap::new();

        for category in &canonical.categories {
            let mut seen_in_category = HashSet::new();

            for athlete in &category.athletes {
                let identity = NormalizedAthleteName::new(&athlete.first_name, &athlete.last_name)
                    .match_name();

                if !seen_in_category.insert((
                    identity.clone(),
                    athlete.gender,
                    athlete.disambiguation,
                )) {
                    report.errors.push(format!(
                        "Category '{}' lists '{}' twice. Remove the duplicate, or set \
                         disambiguation if these are two different people",
                        category.label(),
                        athlete.display_name()
                    ));
                }

                seen.entry((identity, athlete.gender, athlete.disambiguation))
                    .or_default()
                    .push(category.label());
            }
        }

        for ((identity, _, disambiguation), categories) in seen {
            if categories.len() > 1 && disambiguation.is_none() {
                report.warnings.push(format!(
                    "Competition '{}': '{}' appears in {} categories ({}). Set \
                     Disambiguation if these entries refer to different athletes",
                    canonical.competition.slug,
                    identity,
                    categories.len(),
                    categories.join(", ")
                ));
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct ValidationReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl ValidationReport {
    pub fn log_warnings(&self, competition: &str) {
        if self.warnings.is_empty() {
            return;
        }
        warn!(
            competition,
            warnings = self.warnings.len(),
            "Competition validation warnings recorded"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical::models::{
        AthleteData, AttemptData, CategoryData, CompetitionData, FederationData, LiftData,
    };
    use chrono::NaiveDate;
    use osl_domain::{AthleteStatus, CountryCode, Gender, Movement, WeightClassSlug};
    use rust_decimal::Decimal;

    fn announced() -> CanonicalFormat {
        CanonicalFormat {
            sources: vec!["Synthetic test results".into()],
            competition: CompetitionData {
                name: "Test Open".to_string(),
                series: None,
                slug: "test-open".to_string(),
                federation: FederationData {
                    name: "Test Federation".to_string(),
                    abbreviation: None,
                    country: None,
                },
                start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                end_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                city: Some("Paris".to_string()),
                venue: None,
                region: None,
                country: CountryCode::parse("FR").unwrap(),
                status: Some(CompetitionStatus::Upcoming),
                rank_by: None,
                ris_edition: None,
                divisions: std::collections::BTreeMap::new(),
            },
            movements: Vec::new(),
            categories: Vec::new(),
        }
    }

    fn athlete(first: &str, last: &str) -> AthleteData {
        AthleteData {
            first_name: first.to_string(),
            last_name: last.to_string(),
            native_name: None,
            disambiguation: None,
            gender: Gender::M,
            country: Some(CountryCode::parse("FR").unwrap()),
            bodyweight: Some(Decimal::from(80)),
            bodyweight_source: None,
            age: None,
            total: Some(Decimal::from(100)),
            reported_ris: None,
            status: AthleteStatus::Competed,
            place: None,
            status_reason: None,
            lifts: vec![LiftData {
                movement: Movement::Squat,
                attempts: Some(vec![AttemptData {
                    attempt_number: 1,
                    weight: Decimal::from(100),
                    is_successful: true,
                }]),
                best_lift: None,
            }],
        }
    }

    fn completed() -> CanonicalFormat {
        let mut canonical = announced();
        canonical.competition.status = Some(CompetitionStatus::Completed);
        canonical.movements = vec![Movement::Squat];
        canonical.categories = vec![CategoryData {
            division: None,
            gender: Gender::M,
            weight_class_slug: Some(WeightClassSlug::M80),
            weight_class_min: None,
            weight_class_max: None,
            athletes: vec![AthleteData {
                place: Some(1),
                ..athlete("Alice", "Alpha")
            }],
        }];
        canonical
    }

    #[test]
    fn accepts_valid_results() {
        assert!(CanonicalValidator::validate(&completed()).is_ok());
    }

    #[test]
    fn accepts_live_results() {
        let mut canonical = completed();
        canonical.competition.status = Some(CompetitionStatus::Live);
        canonical.categories[0].athletes[0].place = None;
        assert!(CanonicalValidator::validate(&canonical).is_ok());
    }

    #[test]
    fn accepts_valid_announcements() {
        assert!(CanonicalValidator::validate(&announced()).is_ok());
    }

    #[test]
    fn validates_explicit_series_identifiers() {
        let mut canonical = announced();
        canonical.competition.series = Some("organizer-championships-all4".into());
        assert!(CanonicalValidator::validate(&canonical).is_ok());
        for invalid in [
            "",
            " ",
            "Worlds",
            "worlds 2025",
            "-worlds",
            "worlds-",
            "worlds--all4",
            "élite",
        ] {
            canonical.competition.series = Some(invalid.into());
            let error = CanonicalValidator::validate(&canonical).unwrap_err();
            assert!(error.to_string().contains("series"), "{invalid}: {error}");
        }
    }

    #[test]
    fn rejects_unsluggable_federation_names() {
        let mut canonical = completed();
        canonical.competition.federation.name = "---".to_string();

        let error = CanonicalValidator::validate(&canonical)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no letter or digit"), "{error}");
    }

    #[test]
    fn rejects_end_dates_before_start_dates() {
        let mut canonical = completed();
        canonical.competition.end_date = NaiveDate::from_ymd_opt(2025, 12, 31).unwrap();
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn rejects_announcements_when_status_is_not_upcoming() {
        let mut canonical = announced();
        canonical.competition.status = Some(CompetitionStatus::Completed);
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn rejects_announcements_when_status_is_absent() {
        let mut canonical = announced();
        canonical.competition.status = None;
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn rejects_results_when_status_is_upcoming() {
        let mut canonical = completed();
        canonical.competition.status = Some(CompetitionStatus::Upcoming);
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn rejects_results_when_event_is_absent() {
        let mut canonical = completed();
        canonical.movements.clear();
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn accepts_announcements_without_events() {
        let mut canonical = announced();
        canonical.movements.clear();
        assert!(CanonicalValidator::validate(&canonical).is_ok());
    }

    #[test]
    fn requires_the_meet_edition_for_published_scores() {
        let mut canonical = completed();
        canonical.movements = Movement::ALL.to_vec();
        canonical.categories[0].athletes[0].reported_ris = Some(Decimal::from(90));
        assert!(errors(&canonical).contains("ris_edition is required"));
        canonical.competition.ris_edition = Some(2031);
        assert!(errors(&canonical).contains("not a known RIS edition"));
    }

    #[test]
    fn rejects_ris_on_events_without_all_four_lifts() {
        let mut canonical = completed();
        canonical.categories[0].athletes[0].reported_ris = Some(Decimal::from(90));
        assert!(errors(&canonical).contains("ReportedRis requires an MPDS event"));
        canonical.categories[0].athletes[0].reported_ris = None;
        canonical.competition.rank_by = Some(osl_domain::RankBy::Ris);
        assert!(errors(&canonical).contains("rank_by = \"ris\" requires an MPDS event"));
    }

    #[test]
    fn warns_when_bodyweight_and_ris_are_absent() {
        let mut canonical = completed();
        canonical.movements = Movement::ALL.to_vec();
        canonical.categories[0].athletes[0].bodyweight = None;

        let report = CanonicalValidator::validate(&canonical).unwrap();
        assert!(report.warnings.iter().any(|w| w.contains("neither")));
    }

    #[test]
    fn rejects_nonpositive_disambiguation() {
        let mut canonical = completed();
        canonical.categories[0].athletes[0].disambiguation = Some(0);
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn rejects_duplicate_category_entries() {
        let mut canonical = completed();
        canonical.categories[0]
            .athletes
            .push(athlete("Alice", "Alpha"));
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn warns_when_athlete_enters_multiple_categories() {
        let mut canonical = completed();
        let mut second = canonical.categories[0].clone();
        second.weight_class_slug = Some(WeightClassSlug::M87);
        canonical.categories.push(second);

        let report = CanonicalValidator::validate(&canonical).unwrap();
        assert!(report.warnings.iter().any(|w| w.contains("2 categories")));
    }

    #[test]
    fn warns_when_athlete_enters_multiple_divisions() {
        let mut canonical = completed();
        canonical.categories[0].division = Some("Elite".to_string());

        let mut second = canonical.categories[0].clone();
        second.division = Some("Open".to_string());
        canonical.categories.push(second);

        let report = CanonicalValidator::validate(&canonical).unwrap();
        assert!(report.warnings.iter().any(|w| w.contains("2 categories")));
    }

    #[test]
    fn accepts_competitions_without_divisions() {
        assert!(CanonicalValidator::validate(&completed()).is_ok());
    }

    #[test]
    fn requires_divisions_when_competition_uses_them() {
        let mut canonical = completed();
        canonical.categories[0].division = Some("Elite".to_string());

        let mut open = canonical.categories[0].clone();
        open.division = None;
        open.weight_class_slug = Some(WeightClassSlug::M87);
        canonical.categories.push(open);

        let error = CanonicalValidator::validate(&canonical)
            .unwrap_err()
            .to_string();
        assert!(error.contains("every entry needs one"), "{error}");
    }

    #[test]
    fn rejects_case_variant_divisions() {
        let mut canonical = completed();
        canonical.categories[0].division = Some("Elite".to_string());

        let mut shouty = canonical.categories[0].clone();
        shouty.division = Some("elite".to_string());
        shouty.weight_class_slug = Some(WeightClassSlug::M87);
        canonical.categories.push(shouty);

        let error = CanonicalValidator::validate(&canonical)
            .unwrap_err()
            .to_string();
        assert!(error.contains("differ only in case"), "{error}");
    }

    #[test]
    fn accepts_distinct_divisions() {
        let mut canonical = completed();
        canonical.categories[0].division = Some("Elite".to_string());

        let mut open = canonical.categories[0].clone();
        open.division = Some("Open".to_string());
        open.athletes[0].first_name = "Bea".to_string();
        canonical.categories.push(open);

        assert!(CanonicalValidator::validate(&canonical).is_ok());
    }

    fn placed(entries: &[(&str, i64, Option<i16>)]) -> CanonicalFormat {
        let mut canonical = completed();
        canonical.categories[0].athletes = entries
            .iter()
            .map(|(name, total, place)| {
                let mut entry = athlete(name, "Lifter");
                entry.total = Some(Decimal::from(*total));
                entry.lifts[0].attempts.as_mut().unwrap()[0].weight = Decimal::from(*total);
                entry.place = *place;
                entry
            })
            .collect();
        canonical
    }

    fn errors(canonical: &CanonicalFormat) -> String {
        CanonicalValidator::validate(canonical)
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn accepts_places_that_follow_totals() {
        let canonical = placed(&[("Ann", 120, Some(1)), ("Bea", 110, Some(2))]);
        assert!(CanonicalValidator::validate(&canonical).is_ok());
    }

    #[test]
    fn accepts_tied_places_that_skip_the_next() {
        let canonical = placed(&[
            ("Ann", 120, Some(1)),
            ("Bea", 110, Some(2)),
            ("Cid", 110, Some(2)),
            ("Dan", 100, Some(4)),
        ]);
        assert!(CanonicalValidator::validate(&canonical).is_ok());
    }

    #[test]
    fn rejects_places_with_gaps() {
        let canonical = placed(&[("Ann", 120, Some(1)), ("Bea", 110, Some(3))]);
        assert!(errors(&canonical).contains("places must run 1, 2, 3"));
    }

    #[test]
    fn rejects_dense_ties() {
        let canonical = placed(&[
            ("Ann", 120, Some(1)),
            ("Bea", 110, Some(1)),
            ("Cid", 100, Some(2)),
        ]);
        assert!(errors(&canonical).contains("places must run 1, 2, 3"));
    }

    #[test]
    fn rejects_places_against_totals() {
        let canonical = placed(&[("Ann", 110, Some(1)), ("Bea", 120, Some(2))]);
        assert!(errors(&canonical).contains("Place contradicts TotalKg"));
    }

    #[test]
    fn rejects_ties_between_different_totals() {
        let canonical = placed(&[("Ann", 120, Some(1)), ("Bea", 110, Some(1))]);
        assert!(errors(&canonical).contains("Place contradicts TotalKg"));
    }

    #[test]
    fn rejects_partly_placed_contests() {
        let canonical = placed(&[("Ann", 120, Some(1)), ("Bea", 110, None)]);
        assert!(errors(&canonical).contains("have no Place"));
    }

    #[test]
    fn rejects_completed_competitions_without_places() {
        let canonical = placed(&[("Ann", 120, None), ("Bea", 110, None)]);
        assert!(errors(&canonical).contains("2 athlete(s) with a result have no Place"));
    }

    #[test]
    fn leaves_lifters_without_a_result_unplaced() {
        let mut canonical = placed(&[("Ann", 120, Some(1)), ("Bea", 110, None)]);
        let bea = &mut canonical.categories[0].athletes[1];
        bea.total = None;
        bea.lifts.clear();
        assert!(CanonicalValidator::validate(&canonical).is_ok());
    }

    #[test]
    fn rejects_places_on_disqualified_athletes() {
        let mut canonical = placed(&[("Ann", 120, Some(1)), ("Bea", 110, Some(2))]);
        let bea = &mut canonical.categories[0].athletes[1];
        bea.status = AthleteStatus::Disqualified;
        bea.total = None;
        assert!(errors(&canonical).contains("is disqualified and cannot have a Place"));
    }

    #[test]
    fn rejects_places_while_live() {
        let mut canonical = placed(&[("Ann", 120, Some(1))]);
        canonical.competition.status = Some(CompetitionStatus::Live);
        assert!(errors(&canonical).contains("while the competition is live"));
    }

    #[test]
    fn warns_when_places_contradict_published_ris() {
        let mut canonical = placed(&[("Ann", 120, Some(1)), ("Bea", 110, Some(2))]);
        canonical.competition.rank_by = Some(osl_domain::RankBy::Ris);
        canonical.competition.ris_edition = Some(2026);
        canonical.movements = Movement::ALL.to_vec();
        canonical.categories[0].athletes[0].reported_ris = Some(Decimal::from(70));
        canonical.categories[0].athletes[1].reported_ris = Some(Decimal::from(98));
        for athlete in &mut canonical.categories[0].athletes {
            athlete.total = None;
        }
        let report = CanonicalValidator::validate(&canonical).unwrap();
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.contains("Place contradicts ReportedRis")),
            "{:?}",
            report.warnings
        );
    }

    #[test]
    fn rejects_negative_best_lifts() {
        let mut canonical = completed();
        canonical.categories[0].athletes[0].lifts[0].attempts = None;
        canonical.categories[0].athletes[0].lifts[0].best_lift = Some(Decimal::from(-10));
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn rejects_bombed_results_when_status_is_competed() {
        let mut canonical = completed();
        canonical.categories[0].athletes[0].lifts[0].attempts = Some(vec![AttemptData {
            attempt_number: 1,
            weight: Decimal::from(100),
            is_successful: false,
        }]);
        assert!(CanonicalValidator::validate(&canonical).is_err());
    }

    #[test]
    fn accepts_bombed_results_when_disqualified() {
        let mut canonical = completed();
        canonical.categories[0].athletes[0].status = AthleteStatus::Disqualified;
        canonical.categories[0].athletes[0].total = None;
        canonical.categories[0].athletes[0].place = None;
        canonical.categories[0].athletes[0].lifts[0].attempts = Some(vec![AttemptData {
            attempt_number: 1,
            weight: Decimal::from(100),
            is_successful: false,
        }]);
        assert!(CanonicalValidator::validate(&canonical).is_ok());
    }
}
