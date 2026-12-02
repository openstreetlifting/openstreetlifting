use osl_domain::CompetitionStatus;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct CompetitionRow {
    pub competition_id: Uuid,
    pub name: String,
    pub created_at: chrono::NaiveDateTime,
    pub slug: String,
    pub status: CompetitionStatus,
    pub rank_by: Option<osl_domain::RankBy>,
    pub score_name: Option<String>,
    pub federation_id: Uuid,
    pub city: Option<String>,
    pub venue: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub start_date: Option<chrono::NaiveDate>,
    pub end_date: Option<chrono::NaiveDate>,
}
