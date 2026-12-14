use std::collections::HashMap;

use osl_domain::Movement;
use rust_decimal::Decimal;

pub const FILE_NAME: &str = "entries.csv";

pub const DIVISION: &str = "Division";
pub const SEX: &str = "Sex";
pub const CATEGORY_SEX: &str = "CategorySex";
pub const WEIGHT_CLASS: &str = "WeightClassKg";
pub const FIRST_NAME: &str = "FirstName";
pub const LAST_NAME: &str = "LastName";
pub const DISAMBIGUATION: &str = "Disambiguation";
pub const COUNTRY: &str = "Country";
pub const BODYWEIGHT: &str = "BodyweightKg";
pub const REPORTED_RIS: &str = "ReportedRis";
pub const BODYWEIGHT_SOURCE: &str = "BodyweightSource";
pub const REPORTED_RIS_EDITION: &str = "ReportedRisEdition";
pub const REPORTED_SCORE: &str = "ReportedScore";
pub const TOTAL: &str = "TotalKg";
pub const PLACE: &str = "Place";
pub const STATUS: &str = "Status";
pub const STATUS_REASON: &str = "StatusReason";
pub const DISQUALIFIED_FOR: &str = "DisqualifiedFor";
pub const NATIVE_NAME: &str = "NativeName";
pub const AGE: &str = "Age";

pub const OPTIONAL_COLUMNS: [&str; 12] = [
    CATEGORY_SEX,
    FIRST_NAME,
    DISAMBIGUATION,
    STATUS_REASON,
    DISQUALIFIED_FOR,
    DIVISION,
    WEIGHT_CLASS,
    NATIVE_NAME,
    BODYWEIGHT_SOURCE,
    REPORTED_RIS_EDITION,
    AGE,
    REPORTED_SCORE,
];

pub const IDENTITY_COLUMNS: [&str; 11] = [
    SEX,
    FIRST_NAME,
    LAST_NAME,
    DISAMBIGUATION,
    COUNTRY,
    BODYWEIGHT,
    REPORTED_RIS,
    TOTAL,
    PLACE,
    STATUS,
    STATUS_REASON,
];

pub const ATTEMPTS_PER_MOVEMENT: i16 = 3;

#[must_use]
pub fn attempt_column(movement: Movement, attempt: i16) -> String {
    format!("{}{}Kg", movement.column_prefix(), attempt)
}

#[must_use]
pub fn best_column(movement: Movement) -> String {
    format!("Best{}Kg", movement.column_prefix())
}

#[derive(Debug, Clone, Copy, Default)]
#[expect(clippy::struct_excessive_bools)]
pub struct Layout {
    pub mixed: bool,
    pub divisioned: bool,
    pub classed: bool,
    pub disqualification_causes: bool,
    pub native_names: bool,
    pub bodyweight_sources: bool,
    pub reported_ris_editions: bool,
    pub ages: bool,
    pub reported_scores: bool,
}

#[must_use]
pub fn headers(layout: Layout) -> Vec<String> {
    let mut headers: Vec<String> = layout
        .divisioned
        .then(|| DIVISION.to_string())
        .into_iter()
        .collect();

    for column in IDENTITY_COLUMNS {
        headers.push(column.to_string());
        if column == SEX && layout.mixed {
            headers.push(CATEGORY_SEX.to_string());
        }
        if column == SEX && layout.classed {
            headers.push(WEIGHT_CLASS.to_string());
        }
    }

    // Right after StatusReason, the last identity column, so the cause sits
    // beside the note that explains it.
    if layout.disqualification_causes {
        headers.push(DISQUALIFIED_FOR.to_string());
    }
    if layout.native_names {
        headers.push(NATIVE_NAME.to_string());
    }
    if layout.bodyweight_sources {
        headers.push(BODYWEIGHT_SOURCE.to_string());
    }
    if layout.reported_ris_editions {
        headers.push(REPORTED_RIS_EDITION.to_string());
    }
    if layout.ages {
        headers.push(AGE.to_string());
    }
    if layout.reported_scores {
        headers.push(REPORTED_SCORE.to_string());
    }

    for movement in Movement::ALL {
        for attempt in 1..=ATTEMPTS_PER_MOVEMENT {
            headers.push(attempt_column(movement, attempt));
        }
        headers.push(best_column(movement));
    }

    headers
}

#[derive(Debug, Clone, Copy)]
pub struct Attempt {
    pub weight: Decimal,
    pub is_successful: bool,
}

pub fn parse_attempt(cell: &str) -> Result<Option<Attempt>, String> {
    let cell = cell.trim();

    if cell.is_empty() {
        return Ok(None);
    }

    let (raw, is_successful) = cell
        .strip_suffix(['x', 'X'])
        .map_or((cell, true), |raw| (raw.trim_end(), false));

    if raw.is_empty() {
        return Err(format!(
            "'{cell}' has no weight, write a missed lift as 100x"
        ));
    }

    if raw.starts_with('-') {
        return Err(format!(
            "'{cell}' is negative, write a missed lift as {}x",
            raw.trim_start_matches('-')
        ));
    }

    let weight: Decimal = raw
        .parse()
        .map_err(|_| format!("'{cell}' is not a weight, expected something like 100 or 100x"))?;

    Ok(Some(Attempt {
        weight,
        is_successful,
    }))
}

#[must_use]
pub fn render_attempt(attempt: &Attempt) -> String {
    let weight = attempt.weight.normalize();

    if attempt.is_successful {
        weight.to_string()
    } else {
        format!("{weight}x")
    }
}

pub fn parse_decimal(cell: &str) -> Result<Option<Decimal>, String> {
    let cell = cell.trim();

    if cell.is_empty() {
        return Ok(None);
    }

    cell.parse()
        .map(Some)
        .map_err(|_| format!("'{cell}' is not a number"))
}

#[must_use]
pub fn render_decimal(value: Option<Decimal>) -> String {
    value.map_or_default(|v| v.normalize().to_string())
}

#[derive(Debug)]
pub struct Columns {
    index: HashMap<String, usize>,
}

impl Columns {
    pub fn read(header: &csv::StringRecord) -> Result<Self, String> {
        let mut index = HashMap::new();

        if header.iter().any(|name| name.trim() == "Ris") {
            return Err(
                "Ris is no longer supported; rename it to ReportedRis and keep only that column"
                    .into(),
            );
        }

        for (position, name) in header.iter().enumerate() {
            let name = name.trim().to_string();

            if index.insert(name.clone(), position).is_some() {
                return Err(format!("column '{name}' appears twice"));
            }
        }

        let expected = headers(Layout {
            mixed: true,
            divisioned: true,
            classed: true,
            disqualification_causes: true,
            native_names: true,
            bodyweight_sources: true,
            reported_ris_editions: true,
            ages: true,
            reported_scores: true,
        });

        let missing: Vec<&String> = expected
            .iter()
            .filter(|c| !OPTIONAL_COLUMNS.contains(&c.as_str()) && !index.contains_key(*c))
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "missing column(s): {}",
                missing
                    .iter()
                    .map(|c| c.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }

        let unknown: Vec<&String> = index.keys().filter(|c| !expected.contains(c)).collect();
        if !unknown.is_empty() {
            let mut unknown: Vec<&str> = unknown.iter().map(|c| c.as_str()).collect();
            unknown.sort_unstable();
            return Err(format!("unknown column(s): {}", unknown.join(", ")));
        }

        Ok(Self { index })
    }

    #[must_use]
    pub fn has(&self, column: &str) -> bool {
        self.index.contains_key(column)
    }

    #[must_use]
    pub fn get<'a>(&self, record: &'a csv::StringRecord, column: &str) -> &'a str {
        self.index
            .get(column)
            .and_then(|position| record.get(*position))
            .unwrap_or("")
            .trim()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn parses_bare_weights_as_successful() {
        let attempt = parse_attempt("100").unwrap().unwrap();
        assert_eq!(attempt.weight, Decimal::from(100));
        assert!(attempt.is_successful);
    }

    #[test]
    fn parses_x_suffix_as_failed() {
        let attempt = parse_attempt("100x").unwrap().unwrap();
        assert_eq!(attempt.weight, Decimal::from(100));
        assert!(!attempt.is_successful);
    }

    #[test]
    fn preserves_zero_weight_attempts() {
        let good = parse_attempt("0").unwrap().unwrap();
        assert_eq!(good.weight, Decimal::ZERO);
        assert!(good.is_successful);

        let missed = parse_attempt("0x").unwrap().unwrap();
        assert_eq!(missed.weight, Decimal::ZERO);
        assert!(!missed.is_successful);
    }

    #[test]
    fn ignores_empty_attempt_cells() {
        assert!(parse_attempt("").unwrap().is_none());
        assert!(parse_attempt("   ").unwrap().is_none());
    }

    #[test]
    fn suggests_x_suffix_for_negative_weights() {
        let error = parse_attempt("-100").unwrap_err();
        assert!(error.contains("100x"), "{error}");
    }

    #[test]
    fn round_trips_attempts() {
        for cell in ["100", "100x", "0", "0x", "12.5", "12.5x"] {
            let attempt = parse_attempt(cell).unwrap().unwrap();
            assert_eq!(render_attempt(&attempt), cell);
        }
    }

    #[test]
    fn strips_trailing_zeros() {
        let attempt = Attempt {
            weight: Decimal::from_str("100.00").unwrap(),
            is_successful: true,
        };
        assert_eq!(render_attempt(&attempt), "100");
    }

    #[test]
    fn includes_headers_for_all_movements() {
        let headers = headers(Layout::default());
        assert_eq!(headers.len(), 11 + 4 * 4);
        assert!(headers.contains(&"MuscleUp1Kg".to_string()));
        assert!(headers.contains(&"BestSquatKg".to_string()));
    }

    #[test]
    fn prefixes_headers_with_division() {
        let headers = headers(Layout {
            divisioned: true,
            native_names: false,
            ..Layout::default()
        });
        assert_eq!(headers.len(), 12 + 4 * 4);
        assert_eq!(headers[0], DIVISION);
    }

    #[test]
    fn places_the_disqualification_cause_after_its_note() {
        let headers = headers(Layout {
            disqualification_causes: true,
            native_names: true,
            ..Layout::default()
        });
        let reason = headers.iter().position(|c| c == STATUS_REASON).unwrap();
        assert_eq!(headers[reason + 1], DISQUALIFIED_FOR);
        assert!(Columns::read(&csv::StringRecord::from(headers)).is_ok());
    }

    #[test]
    fn places_weight_class_after_sex() {
        let headers = headers(Layout {
            classed: true,
            ..Layout::default()
        });
        assert_eq!(headers.len(), 12 + 4 * 4);
        assert_eq!(headers[0], SEX);
        assert_eq!(headers[1], WEIGHT_CLASS);
    }

    #[test]
    fn places_place_after_total() {
        let headers = headers(Layout::default());
        let total = headers.iter().position(|h| h == TOTAL).unwrap();
        assert_eq!(headers[total + 1], PLACE);
    }

    #[test]
    fn omits_class_header_when_classes_are_absent() {
        assert!(!headers(Layout::default()).contains(&WEIGHT_CLASS.to_string()));
    }

    #[test]
    fn rejects_unknown_columns() {
        let mut header = csv::StringRecord::from(headers(Layout::default()));
        header.push_field("Total");
        let error = Columns::read(&header).unwrap_err();
        assert!(error.contains("Total"), "{error}");
    }

    #[test]
    fn rejects_legacy_ris_headers() {
        for alongside in [false, true] {
            let mut fields = headers(Layout::default());
            if !alongside {
                fields.retain(|field| field != REPORTED_RIS);
            }
            fields.push("Ris".into());
            let error = Columns::read(&csv::StringRecord::from(fields)).unwrap_err();
            assert!(error.contains("Ris is no longer supported"), "{error}");
            assert!(error.contains("ReportedRis"), "{error}");
        }
    }

    #[test]
    fn rejects_legacy_total_headers() {
        for alongside in [false, true] {
            let mut fields = headers(Layout::default());
            if !alongside {
                fields.retain(|field| field != TOTAL);
            }
            fields.push("ReportedTotalKg".into());
            assert!(Columns::read(&csv::StringRecord::from(fields)).is_err());
        }
    }

    #[test]
    fn rejects_missing_required_columns() {
        for column in [
            SEX,
            LAST_NAME,
            COUNTRY,
            BODYWEIGHT,
            REPORTED_RIS,
            TOTAL,
            STATUS,
            "BestSquatKg",
        ] {
            let mut fields = headers(Layout::default());
            fields.retain(|c| c != column);
            let error = Columns::read(&csv::StringRecord::from(fields)).unwrap_err();
            assert!(error.contains(column), "{error}");
        }
    }

    #[test]
    fn rejects_misspelled_optional_columns() {
        for (column, typo) in [
            (FIRST_NAME, "Firstname"),
            (DISAMBIGUATION, "Disambiguaton"),
            (STATUS_REASON, "StatusReasn"),
            (DISQUALIFIED_FOR, "DisqualifiedFro"),
        ] {
            let mut fields = headers(Layout {
                disqualification_causes: true,
                ..Layout::default()
            });
            *fields.iter_mut().find(|field| *field == column).unwrap() = typo.to_string();
            let error = Columns::read(&csv::StringRecord::from(fields)).unwrap_err();
            assert!(error.contains("unknown column"), "{error}");
            assert!(error.contains(typo), "{error}");
        }
    }

    #[test]
    fn accepts_files_without_division_columns() {
        for layout in [
            Layout::default(),
            Layout {
                divisioned: true,
                native_names: false,
                ..Layout::default()
            },
            Layout {
                divisioned: false,
                native_names: true,
                ..Layout::default()
            },
            Layout {
                divisioned: true,
                native_names: true,
                ..Layout::default()
            },
        ] {
            assert!(Columns::read(&csv::StringRecord::from(headers(layout))).is_ok());
        }
    }
}
