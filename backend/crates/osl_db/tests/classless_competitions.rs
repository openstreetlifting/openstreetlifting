use osl_db::repository::competition::CompetitionRepository;
use osl_domain::Gender;
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

async fn competition(pool: &PgPool) -> Uuid {
    let federation_id: Uuid = sqlx::query_scalar(
        "INSERT INTO federations (name) VALUES ('Munich Underground') RETURNING federation_id",
    )
    .fetch_one(pool)
    .await
    .unwrap();

    sqlx::query_scalar(
        "INSERT INTO competitions (name, slug, status, federation_id, start_date, end_date, country, rank_by)
         VALUES ('Underground', 'underground', 'completed', $1, '2026-01-01', '2026-01-01', 'DE', 'ris')
         RETURNING competition_id",
    )
    .bind(federation_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn athlete(pool: &PgPool, name: &str, gender: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO athletes (first_name, last_name, gender, country, slug, match_key)
         VALUES ('Test', $1, $2, 'DE', $1, $1)
         RETURNING athlete_id",
    )
    .bind(name)
    .bind(gender)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn enter(
    pool: &PgPool,
    competition_id: Uuid,
    athlete_id: Uuid,
    ris: Option<i32>,
    place: Option<i16>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO competition_participants
             (competition_id, weight_class_id, athlete_id, status, ris_score, ris_source, place)
         VALUES ($1, NULL, $2, 'competed', $3,
                 CASE WHEN $3::numeric IS NULL THEN NULL ELSE 'reported' END, $4)
         RETURNING participant_id",
    )
    .bind(competition_id)
    .bind(athlete_id)
    .bind(ris.map(Decimal::from))
    .bind(place)
    .fetch_one(pool)
    .await
}

#[sqlx::test(migrations = "./migrations")]
async fn accepts_participants_without_weight_classes(pool: PgPool) {
    let competition_id = competition(&pool).await;
    let athlete_id = athlete(&pool, "Memmer", "M").await;

    enter(&pool, competition_id, athlete_id, Some(84), Some(1))
        .await
        .unwrap();

    let stored: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM competition_participants WHERE weight_class_id IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!(stored, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn accepts_multiple_classless_participants(pool: PgPool) {
    let competition_id = competition(&pool).await;
    let first = athlete(&pool, "Memmer", "M").await;
    let second = athlete(&pool, "Topic", "M").await;

    enter(&pool, competition_id, first, Some(84), Some(1))
        .await
        .unwrap();
    enter(&pool, competition_id, second, Some(55), Some(2))
        .await
        .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_duplicate_classless_entries(pool: PgPool) {
    let competition_id = competition(&pool).await;
    let athlete_id = athlete(&pool, "Memmer", "M").await;

    enter(&pool, competition_id, athlete_id, Some(84), Some(1))
        .await
        .unwrap();

    assert!(
        enter(&pool, competition_id, athlete_id, Some(84), Some(1))
            .await
            .is_err()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn separates_classless_contests_by_gender(pool: PgPool) {
    let competition_id = competition(&pool).await;
    let man = athlete(&pool, "Memmer", "M").await;
    let woman = athlete(&pool, "Weber", "F").await;

    enter(&pool, competition_id, man, Some(84), Some(1))
        .await
        .unwrap();
    enter(&pool, competition_id, woman, Some(83), Some(1))
        .await
        .unwrap();

    let detail = CompetitionRepository::new(&pool)
        .find_by_id_detailed(competition_id)
        .await
        .unwrap();

    assert_eq!(detail.categories.len(), 2);
    for contest in &detail.categories {
        assert_eq!(contest.category.weight_class_id, None);
        assert_eq!(contest.participants.len(), 1);
        assert_eq!(contest.participants[0].rank, Some(1));
    }

    let genders: Vec<Gender> = detail
        .categories
        .iter()
        .map(|contest| contest.category.gender)
        .collect();
    assert!(genders.contains(&Gender::M));
    assert!(genders.contains(&Gender::F));
}

#[sqlx::test(migrations = "./migrations")]
async fn shows_the_imported_place_over_any_score(pool: PgPool) {
    let competition_id = competition(&pool).await;
    let higher_score = athlete(&pool, "Topic", "M").await;
    let winner = athlete(&pool, "Memmer", "M").await;

    enter(&pool, competition_id, higher_score, Some(90), Some(2))
        .await
        .unwrap();
    enter(&pool, competition_id, winner, Some(70), Some(1))
        .await
        .unwrap();

    let detail = CompetitionRepository::new(&pool)
        .find_by_id_detailed(competition_id)
        .await
        .unwrap();

    let ranks: Vec<_> = detail.categories[0]
        .participants
        .iter()
        .map(|participant| (participant.ris_score, participant.rank))
        .collect();
    assert_eq!(
        ranks,
        [
            (Some(Decimal::from(70)), Some(1)),
            (Some(Decimal::from(90)), Some(2))
        ]
    );
}
