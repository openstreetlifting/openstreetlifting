use chrono::Datelike;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use osl_domain::{
    Age, AthleteStatus, CountryCode, DisqualifiedFor, Edition, Gender, Movement, Place,
    WeightClass, WeightClassSlug, event, slugify,
};
use rust_decimal::Decimal;

use super::competition::{self, CompetitionFile, CompetitionSection};
use super::entries::{self, Columns};
use super::models::{AthleteData, AttemptData, CanonicalFormat, CategoryData, LiftData};
use crate::{ImporterError, Result};

pub fn slug_of(directory: &Path) -> Result<String> {
    directory
        .file_name()
        .and_then(|name| name.to_str())
        .map(std::string::ToString::to_string)
        .ok_or_else(|| {
            ImporterError::ImportError(format!(
                "{} has no directory name to take a slug from",
                directory.display()
            ))
        })
}

/// The competition page links to its files at
/// data/competitions/{federation}/{year}/{slug}/, so a directory stored
/// anywhere else would publish a dead link. The path is part of the contract,
/// not a habit.
pub fn check_location(directory: &Path, canonical: &CanonicalFormat) -> Result<()> {
    let expected = expected_location(canonical);

    if directory.ends_with(&expected) {
        return Ok(());
    }

    Err(ImporterError::ValidationError(format!(
        "{} belongs in data/competitions/{}",
        directory.display(),
        expected.display()
    )))
}

fn expected_location(canonical: &CanonicalFormat) -> PathBuf {
    PathBuf::from(slugify(&canonical.competition.federation.name))
        .join(canonical.competition.start_date.year().to_string())
        .join(&canonical.competition.slug)
}

#[must_use]
pub fn is_competition_directory(path: &Path) -> bool {
    path.is_dir()
        && (path.join(competition::FILE_NAME).is_file() || path.join(LEGACY_FILE_NAME).is_file())
}

pub fn collect_competitions(path: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    let mut pending = vec![path.to_path_buf()];

    while let Some(current) = pending.pop() {
        if !current.is_dir() {
            continue;
        }

        if is_competition_directory(&current) {
            found.push(current);
            continue;
        }

        let entries = std::fs::read_dir(&current)
            .map_err(|e| ImporterError::ImportError(format!("{}: {e}", current.display())))?;

        for entry in entries {
            let entry = entry
                .map_err(|e| ImporterError::ImportError(format!("{}: {e}", current.display())))?;
            pending.push(entry.path());
        }
    }

    Ok(())
}

/// The file was called competition.toml until the rename, and a directory still
/// holding one would otherwise be skipped without a word.
const LEGACY_FILE_NAME: &str = "meet.toml";

pub fn read(directory: &Path) -> Result<CanonicalFormat> {
    let slug = slug_of(directory)?;
    let competition_path = directory.join(competition::FILE_NAME);

    if !competition_path.is_file() && directory.join(LEGACY_FILE_NAME).is_file() {
        return Err(ImporterError::ValidationError(format!(
            "{} holds a {LEGACY_FILE_NAME}, which is now called {}. Rename it.",
            directory.display(),
            competition::FILE_NAME
        )));
    }

    let text = std::fs::read_to_string(&competition_path)
        .map_err(|e| ImporterError::ImportError(format!("{}: {e}", competition_path.display())))?;

    let parsed: CompetitionFile = toml::from_str(&text).map_err(|e| {
        ImporterError::ValidationError(format!("{}: {e}", competition_path.display()))
    })?;

    let movements = match parsed.event.as_deref() {
        Some(event) => event::movements(event).map_err(|e| {
            ImporterError::ValidationError(format!("{}: {e}", competition_path.display()))
        })?,
        None => Vec::new(),
    };

    let entries_path = directory.join(entries::FILE_NAME);
    let categories = if entries_path.is_file() {
        read_entries(&entries_path, &movements)?
    } else {
        Vec::new()
    };

    let CompetitionFile {
        sources,
        competition,
        federation,
        ..
    } = parsed;

    Ok(CanonicalFormat {
        sources,
        competition: competition.into_data(slug, federation),
        movements,
        categories,
    })
}

pub fn render(canonical: &CanonicalFormat) -> Result<(String, Option<String>)> {
    let event = if canonical.movements.is_empty() {
        None
    } else {
        Some(
            canonical
                .movements
                .iter()
                .map(osl_domain::Movement::code)
                .collect(),
        )
    };

    let file = CompetitionFile {
        event,
        sources: canonical.sources.clone(),
        competition: CompetitionSection::from_data(&canonical.competition),
        federation: canonical.competition.federation.clone(),
    };

    let rendered = toml::to_string_pretty(&file).map_err(|e| {
        ImporterError::ImportError(format!("writing {}: {e}", competition::FILE_NAME))
    })?;

    let entries = if canonical.categories.is_empty() {
        None
    } else {
        Some(render_entries(canonical)?)
    };

    Ok((rendered, entries))
}

pub fn write(directory: &Path, canonical: &CanonicalFormat) -> Result<()> {
    let (competition_text, entries_text) = render(canonical)?;

    std::fs::write(directory.join(competition::FILE_NAME), competition_text)
        .map_err(|e| ImporterError::ImportError(format!("{}: {e}", directory.display())))?;

    if let Some(entries_text) = entries_text {
        std::fs::write(directory.join(entries::FILE_NAME), entries_text)
            .map_err(|e| ImporterError::ImportError(format!("{}: {e}", directory.display())))?;
    }

    Ok(())
}

fn read_entries(path: &Path, movements: &[Movement]) -> Result<Vec<CategoryData>> {
    let mut reader = csv::Reader::from_path(path)
        .map_err(|e| ImporterError::ImportError(format!("{}: {e}", path.display())))?;

    let header = reader
        .headers()
        .map_err(|e| ImporterError::ImportError(format!("{}: {e}", path.display())))?
        .clone();

    let columns = Columns::read(&header)
        .map_err(|e| ImporterError::ValidationError(format!("{}: {e}", path.display())))?;

    let mut categories: Vec<CategoryData> = Vec::new();

    for (offset, record) in reader.records().enumerate() {
        let line = offset + 2;
        let record = record.map_err(|e| {
            ImporterError::ValidationError(format!("{} line {line}: {e}", path.display()))
        })?;

        let (division, gender, bound, athlete) =
            read_entry(&columns, &record, movements).map_err(|e| {
                ImporterError::ValidationError(format!("{} line {line}: {e}", path.display()))
            })?;

        let (slug, min, max) = weight_class_bounds(gender, bound);

        let existing = categories.iter_mut().find(|c| {
            c.division == division
                && c.gender == gender
                && c.weight_class_slug == slug
                && c.weight_class_min == min
                && c.weight_class_max == max
        });

        if let Some(existing) = existing {
            existing.athletes.push(athlete);
            continue;
        }

        categories.push(CategoryData {
            division,
            gender,
            weight_class_slug: slug,
            weight_class_min: min,
            weight_class_max: max,
            athletes: vec![athlete],
        });
    }

    Ok(categories)
}

type Entry = (Option<String>, Gender, Option<WeightClass>, AthleteData);

fn read_entry(
    columns: &Columns,
    record: &csv::StringRecord,
    movements: &[Movement],
) -> std::result::Result<Entry, String> {
    let division = optional(columns, record, entries::DIVISION);
    let gender = Gender::from_str(columns.get(record, entries::SEX))?;
    if gender == Gender::Mx {
        return Err("Sex must be M or F; use CategorySex=MX for a mixed contest".into());
    }
    let category_gender = optional(columns, record, entries::CATEGORY_SEX)
        .map(|value| Gender::from_str(&value))
        .transpose()?
        .unwrap_or(gender);
    if category_gender != Gender::Mx && category_gender != gender {
        return Err("CategorySex must match Sex or be MX".into());
    }

    let weight_class = optional(columns, record, entries::WEIGHT_CLASS)
        .map(|cell| parse_weight_class(&cell))
        .transpose()?;

    // A mononym goes in LastName, so that is the required half of a name.
    let first_name = optional(columns, record, entries::FIRST_NAME).unwrap_or_default();
    let last_name = required(columns, record, entries::LAST_NAME)?;
    let native_name = optional(columns, record, entries::NATIVE_NAME);
    let country = optional(columns, record, entries::COUNTRY)
        .map(|raw| CountryCode::parse(&raw))
        .transpose()?;

    let disambiguation = match optional(columns, record, entries::DISAMBIGUATION) {
        Some(raw) => Some(
            raw.parse::<i16>()
                .map_err(|_| format!("{} '{raw}' is not a number", entries::DISAMBIGUATION))?,
        ),
        None => None,
    };

    let bodyweight = entries::parse_decimal(columns.get(record, entries::BODYWEIGHT))
        .map_err(|e| format!("{}: {e}", entries::BODYWEIGHT))?;

    let age = optional(columns, record, entries::AGE)
        .map(|raw| Age::parse(&raw))
        .transpose()?;

    let reported_ris = entries::parse_decimal(columns.get(record, entries::REPORTED_RIS))
        .map_err(|e| format!("{}: {e}", entries::REPORTED_RIS))?;
    let reported_score = entries::parse_decimal(columns.get(record, entries::REPORTED_SCORE))
        .map_err(|e| format!("{}: {e}", entries::REPORTED_SCORE))?;
    let bodyweight_source = optional(columns, record, entries::BODYWEIGHT_SOURCE)
        .map(|source| source.parse())
        .transpose()?;
    let reported_ris_edition = optional(columns, record, entries::REPORTED_RIS_EDITION)
        .map(|raw| {
            let year = raw
                .parse::<i32>()
                .map_err(|_| format!("ReportedRisEdition '{raw}' is not a year"))?;
            Edition::from_year(year).ok_or_else(|| format!("unknown ReportedRisEdition '{year}'"))
        })
        .transpose()?;

    let status = match optional(columns, record, entries::STATUS) {
        Some(raw) => AthleteStatus::from_str(&raw)?,
        None => AthleteStatus::Competed,
    };

    let athlete = AthleteData {
        first_name,
        last_name,
        native_name,
        disambiguation,
        gender,
        country,
        bodyweight,
        bodyweight_source,
        age,
        reported_ris,
        reported_ris_edition,
        total: entries::parse_decimal(columns.get(record, entries::TOTAL))
            .map_err(|e| format!("{}: {e}", entries::TOTAL))?,
        reported_score,
        place: optional(columns, record, entries::PLACE)
            .map(|raw| Place::parse(&raw))
            .transpose()?,
        status,
        status_reason: optional(columns, record, entries::STATUS_REASON),
        disqualified_for: optional(columns, record, entries::DISQUALIFIED_FOR)
            .map(|raw| DisqualifiedFor::from_str(&raw))
            .transpose()
            .map_err(|e| format!("{}: {e}", entries::DISQUALIFIED_FOR))?,
        lifts: read_lifts(columns, record, movements)?,
    };

    Ok((division, category_gender, weight_class, athlete))
}

fn read_lifts(
    columns: &Columns,
    record: &csv::StringRecord,
    movements: &[Movement],
) -> std::result::Result<Vec<LiftData>, String> {
    let mut lifts = Vec::new();

    for movement in Movement::ALL {
        let mut attempts = Vec::new();

        for number in 1..=entries::ATTEMPTS_PER_MOVEMENT {
            let column = entries::attempt_column(movement, number);
            let attempt = entries::parse_attempt(columns.get(record, &column))
                .map_err(|e| format!("{column}: {e}"))?;

            if let Some(attempt) = attempt {
                attempts.push(AttemptData {
                    attempt_number: number,
                    weight: attempt.weight,
                    is_successful: attempt.is_successful,
                });
            }
        }

        let best_column = entries::best_column(movement);
        let best = entries::parse_decimal(columns.get(record, &best_column))
            .map_err(|e| format!("{best_column}: {e}"))?;

        if attempts.is_empty() && best.is_none() {
            continue;
        }

        if !movements.contains(&movement) {
            return Err(format!(
                "{} is not in the event, so its columns must be empty",
                movement.as_str()
            ));
        }

        let has_attempts = !attempts.is_empty();

        let lift = LiftData {
            movement,
            attempts: has_attempts.then_some(attempts),
            best_lift: best,
        };
        if has_attempts && best.is_some() {
            lift.validated_best()?;
        }
        lifts.push(lift);
    }

    Ok(lifts)
}

#[expect(clippy::too_many_lines)]
fn render_entries(canonical: &CanonicalFormat) -> Result<String> {
    let mut writer = csv::Writer::from_writer(Vec::new());

    let layout = entries::Layout {
        mixed: canonical
            .categories
            .iter()
            .any(|category| category.gender == Gender::Mx),
        divisioned: canonical
            .categories
            .iter()
            .any(|category| category.division.is_some()),
        classed: canonical
            .categories
            .iter()
            .any(|category| category.bounds() != (None, None)),
        disqualification_causes: canonical
            .categories
            .iter()
            .flat_map(|category| &category.athletes)
            .any(|athlete| athlete.disqualified_for.is_some()),
        native_names: canonical
            .categories
            .iter()
            .flat_map(|category| &category.athletes)
            .any(|athlete| athlete.native_name.is_some()),
        bodyweight_sources: canonical
            .categories
            .iter()
            .flat_map(|c| &c.athletes)
            .any(|athlete| athlete.bodyweight_source.is_some()),
        reported_ris_editions: canonical
            .categories
            .iter()
            .flat_map(|c| &c.athletes)
            .any(|athlete| athlete.reported_ris_edition.is_some()),
        ages: canonical
            .categories
            .iter()
            .flat_map(|c| &c.athletes)
            .any(|athlete| athlete.age.is_some()),
        reported_scores: canonical
            .categories
            .iter()
            .flat_map(|c| &c.athletes)
            .any(|athlete| athlete.reported_score.is_some()),
    };

    writer
        .write_record(entries::headers(layout))
        .map_err(|e| ImporterError::ImportError(format!("writing {}: {e}", entries::FILE_NAME)))?;

    for category in &canonical.categories {
        let weight_class = weight_class_cell(category);

        for athlete in &category.athletes {
            let mut row: Vec<String> = layout
                .divisioned
                .then(|| category.division.clone().unwrap_or_default())
                .into_iter()
                .collect();

            row.push(athlete.gender.as_str().to_string());
            if layout.mixed {
                row.push(if category.gender == Gender::Mx {
                    "MX".into()
                } else {
                    String::new()
                });
            }
            if layout.classed {
                row.push(weight_class.clone());
            }

            row.extend([
                athlete.first_name.clone(),
                athlete.last_name.clone(),
                athlete.disambiguation.map_or_default(|d| d.to_string()),
                athlete
                    .country
                    .map_or_default(|country| country.as_str().to_owned()),
                entries::render_decimal(athlete.bodyweight),
                entries::render_decimal(athlete.reported_ris),
                entries::render_decimal(athlete.total),
                athlete.place.map_or_default(|place| place.to_string()),
                athlete.status.as_str().to_string(),
                athlete.status_reason.clone().unwrap_or_default(),
            ]);

            if layout.disqualification_causes {
                row.push(
                    athlete
                        .disqualified_for
                        .map_or_default(|cause| cause.as_str().to_string()),
                );
            }
            if layout.native_names {
                row.push(athlete.native_name.clone().unwrap_or_default());
            }
            if layout.bodyweight_sources {
                row.push(
                    athlete
                        .bodyweight_source()
                        .map_or_default(|source| source.as_str().to_string()),
                );
            }
            if layout.reported_ris_editions {
                row.push(
                    athlete
                        .reported_ris_edition
                        .map_or_default(|edition| edition.year().to_string()),
                );
            }
            if layout.ages {
                row.push(athlete.age.map_or_default(|age| age.to_string()));
            }
            if layout.reported_scores {
                row.push(entries::render_decimal(athlete.reported_score));
            }

            for movement in Movement::ALL {
                let lift = athlete.lifts.iter().find(|l| l.movement == movement);

                for number in 1..=entries::ATTEMPTS_PER_MOVEMENT {
                    let cell = lift
                        .and_then(|l| l.attempts.as_ref())
                        .and_then(|attempts| attempts.iter().find(|a| a.attempt_number == number))
                        .map_or_default(|a| {
                            entries::render_attempt(&entries::Attempt {
                                weight: a.weight,
                                is_successful: a.is_successful,
                            })
                        });

                    row.push(cell);
                }

                row.push(entries::render_decimal(
                    lift.and_then(super::models::LiftData::best),
                ));
            }

            writer.write_record(&row).map_err(|e| {
                ImporterError::ImportError(format!("writing {}: {e}", entries::FILE_NAME))
            })?;
        }
    }

    let bytes = writer
        .into_inner()
        .map_err(|e| ImporterError::ImportError(format!("writing {}: {e}", entries::FILE_NAME)))?;

    String::from_utf8(bytes)
        .map_err(|e| ImporterError::ImportError(format!("writing {}: {e}", entries::FILE_NAME)))
}

fn required(
    columns: &Columns,
    record: &csv::StringRecord,
    column: &str,
) -> std::result::Result<String, String> {
    let value = columns.get(record, column);

    if value.is_empty() {
        return Err(format!("{column} is empty"));
    }

    Ok(value.to_string())
}

fn optional(columns: &Columns, record: &csv::StringRecord, column: &str) -> Option<String> {
    let value = columns.get(record, column);
    (!value.is_empty()).then(|| value.to_string())
}

fn parse_weight_class(cell: &str) -> std::result::Result<WeightClass, String> {
    let invalid = || format!("'{cell}' is not a weight class, expected 80 or 101+");

    let class = match cell.strip_suffix('+') {
        Some(base) => base
            .parse()
            .map(WeightClass::Above)
            .map_err(|_| invalid())?,
        None => cell.parse().map(WeightClass::UpTo).map_err(|_| invalid())?,
    };

    // Every stored bound is above zero, so a class open at the bottom has no row
    // to live in. Catching it here is the difference between a file that fails
    // validation and one that passes and then dies partway through an import.
    let bound = match class {
        WeightClass::Above(min) => min,
        WeightClass::UpTo(max) => max,
    };

    if bound <= Decimal::ZERO {
        return Err(format!(
            "weight class '{cell}' has a bound of zero or less. Leave the column out \
             entirely for a meet with no weight classes"
        ));
    }

    Ok(class)
}

type Bounds = (Option<WeightClassSlug>, Option<Decimal>, Option<Decimal>);

fn weight_class_bounds(gender: Gender, bound: Option<WeightClass>) -> Bounds {
    let Some(bound) = bound else {
        return (None, None, None);
    };

    let candidate = match bound {
        WeightClass::UpTo(max) => format!("{}-{}", gender.as_str(), max.normalize()),
        WeightClass::Above(min) => format!("{}+{}", gender.as_str(), min.normalize()),
    };

    if let Ok(slug) = WeightClassSlug::from_str(&candidate) {
        return (Some(slug), None, None);
    }

    match bound {
        WeightClass::UpTo(max) => (None, None, Some(max)),
        WeightClass::Above(min) => (None, Some(min), None),
    }
}

fn weight_class_cell(category: &CategoryData) -> String {
    let (min, max) = category.bounds();

    match WeightClass::of(min, max) {
        Some(WeightClass::UpTo(max)) => max.normalize().to_string(),
        Some(WeightClass::Above(min)) => format!("{}+", min.normalize()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_weight_class_bounds() {
        assert_eq!(parse_weight_class("80"), Ok(WeightClass::UpTo(80.into())));
        assert_eq!(
            parse_weight_class("101+"),
            Ok(WeightClass::Above(101.into()))
        );
    }

    #[test]
    fn rejects_nonpositive_class_bounds() {
        assert!(parse_weight_class("0+").is_err());
        assert!(parse_weight_class("0").is_err());
        assert!(parse_weight_class("-5").is_err());
    }

    #[test]
    fn rejects_nonnumeric_classes() {
        assert!(parse_weight_class("D/C").is_err());
        assert!(parse_weight_class("").is_err());
    }

    fn entry(
        layout: entries::Layout,
        cells: &[(&str, &str)],
    ) -> std::result::Result<Entry, String> {
        let headers = entries::headers(layout);
        let columns = Columns::read(&csv::StringRecord::from(headers.clone()))?;

        let row: Vec<String> = headers
            .iter()
            .map(|header| {
                cells
                    .iter()
                    .find(|(column, _)| column == header)
                    .map_or_default(|(_, value)| (*value).to_string())
            })
            .collect();

        read_entry(&columns, &csv::StringRecord::from(row), &[Movement::PullUp])
    }

    const NAMED: [(&str, &str); 3] = [
        (entries::SEX, "M"),
        (entries::LAST_NAME, "Memmer"),
        (entries::COUNTRY, "DE"),
    ];

    #[test]
    fn returns_none_when_class_header_is_absent() {
        let mut cells = NAMED.to_vec();
        cells.push((entries::REPORTED_RIS, "84.66"));

        let (_, _, weight_class, _) = entry(entries::Layout::default(), &cells).unwrap();

        assert_eq!(weight_class, None);
    }

    #[test]
    fn reads_places() {
        let layout = entries::Layout::default();
        let mut cells = NAMED.to_vec();
        cells.push((entries::PLACE, "2"));
        let (_, _, _, athlete) = entry(layout, &cells).unwrap();
        assert_eq!(athlete.place.map(Place::get), Some(2));

        for invalid in ["0", "-1", "first", "1.5"] {
            let mut cells = NAMED.to_vec();
            cells.push((entries::PLACE, invalid));
            assert!(entry(layout, &cells).is_err(), "{invalid}");
        }
    }

    #[test]
    fn returns_none_when_class_cell_is_empty() {
        let layout = entries::Layout {
            mixed: false,
            classed: true,
            ..entries::Layout::default()
        };

        let (_, _, weight_class, _) = entry(layout, &NAMED).unwrap();

        assert_eq!(weight_class, None);
    }

    #[test]
    fn omits_class_columns_when_rendering_classless_contests() {
        assert_eq!(
            weight_class_cell(&CategoryData {
                division: None,
                gender: Gender::M,
                weight_class_slug: None,
                weight_class_min: None,
                weight_class_max: None,
                athletes: Vec::new(),
            }),
            ""
        );
    }
}
