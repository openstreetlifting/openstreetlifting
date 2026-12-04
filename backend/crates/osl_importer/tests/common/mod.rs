#![allow(dead_code)]

use chrono::NaiveDate;
use osl_domain::{
    AthleteStatus, CompetitionStatus, CountryCode, Edition, Gender, Movement, Place, RankBy,
    WeightClassSlug, ris,
};
use osl_importer::canonical::models::{
    AthleteData, AttemptData, CanonicalFormat, CategoryData, CompetitionData, FederationData,
    LiftData,
};
use osl_importer::canonical::transformer::CanonicalTransformer;
use rust_decimal::Decimal;
use sqlx::PgPool;
use std::str::FromStr;

pub fn decimal(raw: &str) -> Decimal {
    Decimal::from_str(raw).expect("test weight should parse")
}

pub fn competition(slug: &str, categories: Vec<CategoryData>) -> CanonicalFormat {
    CanonicalFormat {
        sources: vec!["Synthetic test results".into()],
        competition: CompetitionData {
            name: slug.to_string(),
            series: None,
            slug: slug.to_string(),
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
            status: Some(CompetitionStatus::Completed),
            rank_by: RankBy::Total,
            score_name: None,
            divisions: std::collections::BTreeMap::new(),
        },
        movements: Movement::ALL.to_vec(),
        categories,
    }
}

pub fn announcement(slug: &str) -> CanonicalFormat {
    let mut canonical = competition(slug, Vec::new());
    canonical.competition.status = Some(CompetitionStatus::Upcoming);
    canonical.movements.clear();
    canonical
}

pub fn category(slug: WeightClassSlug, athletes: Vec<AthleteData>) -> CategoryData {
    let gender = if slug.as_str().starts_with('F') {
        Gender::F
    } else {
        Gender::M
    };

    CategoryData {
        division: None,
        gender,
        weight_class_slug: Some(slug),
        weight_class_min: None,
        weight_class_max: None,
        athletes,
    }
}

pub fn open_category(gender: Gender, min: &str, athletes: Vec<AthleteData>) -> CategoryData {
    CategoryData {
        division: None,
        gender,
        weight_class_slug: None,
        weight_class_min: Some(decimal(min)),
        weight_class_max: None,
        athletes,
    }
}

pub fn men_80(athletes: Vec<AthleteData>) -> CategoryData {
    category(WeightClassSlug::M80, athletes)
}

pub fn classic_competition(slug: &str, athletes: Vec<AthleteData>) -> CanonicalFormat {
    let mut canonical = competition(slug, vec![men_80(athletes)]);
    canonical.movements = vec![Movement::PullUp, Movement::Dips];
    canonical
}

pub fn classic_athlete(first: &str, last: &str, pull_up: &str, dips: &str) -> AthleteData {
    let athlete = best(athlete(first, last), Movement::PullUp, pull_up);
    best(athlete, Movement::Dips, dips)
}

pub fn in_division(mut category: CategoryData, division: &str) -> CategoryData {
    category.division = Some(division.to_string());
    category
}

pub fn athlete(first: &str, last: &str) -> AthleteData {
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
        reported_ris_edition: None,
        reported_score: None,
        total: None,
        reported_ris: None,
        status: AthleteStatus::Competed,
        place: None,
        status_reason: None,
        lifts: Vec::new(),
    }
}

pub fn from(mut athlete: AthleteData, country: &str) -> AthleteData {
    athlete.country = Some(CountryCode::parse(country).expect("test country should parse"));
    athlete
}

pub fn weighing(mut athlete: AthleteData, bodyweight: &str) -> AthleteData {
    athlete.bodyweight = Some(decimal(bodyweight));
    athlete
}

pub fn scored(mut athlete: AthleteData, ris: &str) -> AthleteData {
    athlete.bodyweight = None;
    athlete.reported_ris = Some(decimal(ris));
    athlete
}

pub fn disqualified(mut athlete: AthleteData, reason: Option<&str>) -> AthleteData {
    athlete.status = AthleteStatus::Disqualified;
    athlete.status_reason = reason.map(std::string::ToString::to_string);
    athlete
}

pub fn no_show(mut athlete: AthleteData, reason: Option<&str>) -> AthleteData {
    athlete.status = AthleteStatus::NoShow;
    athlete.status_reason = reason.map(std::string::ToString::to_string);
    athlete.bodyweight = None;
    athlete.lifts.clear();
    athlete
}

pub const fn numbered(mut athlete: AthleteData, disambiguation: i16) -> AthleteData {
    athlete.disambiguation = Some(disambiguation);
    athlete
}

pub fn best(mut athlete: AthleteData, movement: Movement, weight: &str) -> AthleteData {
    athlete.lifts.push(LiftData {
        movement,
        attempts: None,
        best_lift: Some(decimal(weight)),
    });
    athlete
}

pub fn attempts(
    mut athlete: AthleteData,
    movement: Movement,
    cells: &[(&str, bool)],
) -> AthleteData {
    let attempts = cells
        .iter()
        .enumerate()
        .map(|(index, (weight, is_successful))| AttemptData {
            attempt_number: i16::try_from(index + 1).expect("test attempt number fits i16"),
            weight: decimal(weight),
            is_successful: *is_successful,
        })
        .collect();

    athlete.lifts.push(LiftData {
        movement,
        attempts: Some(attempts),
        best_lift: None,
    });
    athlete
}

pub fn lifting(athlete: AthleteData, weights: [&str; 4]) -> AthleteData {
    Movement::ALL
        .into_iter()
        .zip(weights)
        .fold(athlete, |athlete, (movement, weight)| {
            attempts(athlete, movement, &[(weight, true)])
        })
}

pub async fn import(pool: &PgPool, canonical: CanonicalFormat) {
    try_import(pool, canonical)
        .await
        .expect("import should succeed");
}

pub async fn try_import(pool: &PgPool, mut canonical: CanonicalFormat) -> osl_importer::Result<()> {
    for category in &mut canonical.categories {
        for athlete in &mut category.athletes {
            if athlete.total.is_none() {
                athlete.total = athlete.total_from_lifts(&canonical.movements);
            }
        }
    }
    place(&mut canonical);
    CanonicalTransformer::new(pool)
        .import_to_database(canonical)
        .await
}

pub fn validate(
    canonical: &CanonicalFormat,
) -> osl_importer::Result<osl_importer::canonical::validator::ValidationReport> {
    let mut canonical = canonical.clone();
    place(&mut canonical);
    osl_importer::canonical::validator::CanonicalValidator::validate(&canonical)
}

pub fn prepare(canonical: &mut CanonicalFormat) -> osl_importer::Result<()> {
    place(canonical);
    osl_importer::canonical::format::prepare(canonical)
}

pub fn place(canonical: &mut CanonicalFormat) {
    if !matches!(
        canonical.competition.status,
        None | Some(CompetitionStatus::Completed)
    ) {
        return;
    }
    for index in 0..canonical.categories.len() {
        let category = &canonical.categories[index];
        if category
            .athletes
            .iter()
            .any(|athlete| athlete.place.is_some())
        {
            continue;
        }
        let rule = canonical.rank_by_for(category);
        let mut ranked: Vec<(usize, Decimal, Decimal, Option<Decimal>)> = category
            .athletes
            .iter()
            .enumerate()
            .filter(|(_, athlete)| athlete.status == AthleteStatus::Competed)
            .filter_map(|(position, athlete)| {
                let total = athlete
                    .total
                    .or_else(|| athlete.total_from_lifts(&canonical.movements));
                let value = match rule {
                    RankBy::Total => total?,
                    RankBy::Score => athlete.reported_score?,
                    RankBy::Ris => athlete.reported_ris.or_else(|| {
                        (canonical.movements == Movement::ALL && athlete.gender != Gender::Mx)
                            .then_some(())?;
                        Some(ris::compute(
                            athlete.bodyweight?,
                            total?,
                            athlete.gender,
                            Edition::CURRENT,
                        ))
                    })?,
                };
                Some((
                    position,
                    value,
                    total.unwrap_or_default(),
                    athlete.bodyweight,
                ))
            })
            .collect();
        ranked.sort_by(|a, b| {
            b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(
                a.3.unwrap_or(Decimal::MAX)
                    .cmp(&b.3.unwrap_or(Decimal::MAX)),
            )
        });
        let mut places = Vec::with_capacity(ranked.len());
        for (rank, entry) in ranked.iter().enumerate() {
            let shared = rank > 0 && {
                let previous = &ranked[rank - 1];
                (previous.1, previous.2, previous.3) == (entry.1, entry.2, entry.3)
            };
            let place = if shared {
                places[rank - 1]
            } else {
                Place::new(u8::try_from(rank + 1).unwrap()).unwrap()
            };
            places.push(place);
        }
        for ((position, ..), place) in ranked.iter().zip(places) {
            canonical.categories[index].athletes[*position].place = Some(place);
        }
    }
}
