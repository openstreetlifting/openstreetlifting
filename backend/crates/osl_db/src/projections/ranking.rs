use chrono::NaiveDate;
use osl_domain::{AthleteStatus, Gender, RisSource};
use rust_decimal::Decimal;
use sqlx::FromRow;
use uuid::Uuid;

use crate::params::RankingMovement;

#[derive(Debug, FromRow)]
pub struct RankingRow {
    pub participant_id: Uuid,
    pub rank: i64,
    pub athlete_id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub slug: String,
    pub country: Option<String>,
    pub gender: Gender,
    pub instagram_handle: Option<String>,
    pub bodyweight: Option<Decimal>,
    pub status: AthleteStatus,
    pub status_reason: Option<String>,
    pub division: Option<String>,
    pub weight_class_min: Option<Decimal>,
    pub weight_class_max: Option<Decimal>,
    pub competition_id: Uuid,
    pub competition_name: String,
    pub competition_slug: String,
    pub start_date: Option<NaiveDate>,
    pub federation_name: String,
    pub federation_abbreviation: Option<String>,
    pub muscleup: Option<Decimal>,
    pub pullup: Option<Decimal>,
    pub dips: Option<Decimal>,
    pub squat: Option<Decimal>,
    pub total: Option<Decimal>,
    pub event_code: Option<String>,
    pub ris_score: Option<Decimal>,
    pub ris_source: Option<RisSource>,
}

#[derive(Debug, FromRow)]
pub struct AthleteMetricStandingRow {
    pub metric: RankingMovement,
    pub value: Decimal,
    pub weight_class_min: Option<Decimal>,
    pub weight_class_max: Option<Decimal>,
    pub global_place: i64,
    pub global_field: i64,
    pub country: Option<String>,
    pub country_place: i64,
    pub country_field: i64,
}

#[derive(Debug, FromRow)]
pub struct AthleteNeighborRow {
    pub scope: String,
    pub athlete_id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub slug: String,
    pub country: Option<String>,
    pub weight_class_min: Option<Decimal>,
    pub weight_class_max: Option<Decimal>,
    pub value: Decimal,
    /// Signed difference from the profile athlete's total.
    pub gap: Decimal,
    pub place: i64,
    pub field: i64,
    pub competition_name: String,
    pub competition_slug: String,
    pub competition_date: Option<NaiveDate>,
}

#[derive(Debug, FromRow)]
pub struct SeriesOption {
    pub series: String,
    pub name: String,
    pub federation: String,
}

#[derive(Debug)]
pub struct RankingFacets {
    pub classes: Vec<String>,
    pub countries: Vec<String>,
    pub federations: Vec<String>,
    pub series: Vec<SeriesOption>,
    pub years: Vec<i32>,
}
