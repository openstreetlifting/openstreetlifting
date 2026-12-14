use osl_db::filter::Filters;
use osl_db::params::{RankingFilter, RankingMovement, SortDirection};
use osl_db::repository::{
    athlete::AthleteRepository, competition::CompetitionRepository, ranking::RankingRepository,
};
use osl_domain::{AthleteStatus, DisqualifiedFor, Movement};
use osl_importer::canonical::models::AthleteData;
use rust_decimal::Decimal;
use sqlx::PgPool;

mod common;

use common::{
    athlete, attempts, competition, disqualified as thrown_out, disqualified_for, import, lifting,
    men_80,
};

const MOVEMENT_BOARDS: [RankingMovement; 4] = [
    RankingMovement::Muscleup,
    RankingMovement::Pullup,
    RankingMovement::Dips,
    RankingMovement::Squat,
];

async fn board(pool: &PgPool, movement: RankingMovement) -> (Vec<String>, i64) {
    let filter = RankingFilter {
        by: Filters::default(),
        name: None,
        movement,
        direction: SortDirection::Desc,
        event: osl_domain::FULL_EVENT.to_string(),
        offset: 0,
        limit: 50,
    };
    let (rows, count) = RankingRepository::new(pool)
        .get_global_ranking(&filter)
        .await
        .unwrap();

    (rows.into_iter().map(|r| r.last_name).collect(), count)
}

/// Missed every muscle-up, then made the other three lifts.
fn disqualified() -> AthleteData {
    let lifter = attempts(
        athlete("Dan", "Disqualified"),
        Movement::MuscleUp,
        &[("50", false), ("50", false), ("50", false)],
    );
    let lifter = [
        (Movement::PullUp, "90"),
        (Movement::Dips, "130"),
        (Movement::Squat, "200"),
    ]
    .into_iter()
    .fold(lifter, |lifter, (movement, weight)| {
        attempts(lifter, movement, &[(weight, true)])
    });
    disqualified_for(
        thrown_out(lifter, Some("Bombed the muscle-up")),
        DisqualifiedFor::Bombed,
    )
}

/// Made every lift, each heavier than `clean`'s, but the result was thrown out
/// as a whole: the shape of a lifter who missed the weight class.
fn ruled_out(cause: Option<DisqualifiedFor>) -> AthleteData {
    let lifter = thrown_out(
        lifting(
            athlete("Hugo", "Overweight"),
            ["37.5", "100", "132.5", "200"],
        ),
        None,
    );
    match cause {
        Some(cause) => disqualified_for(lifter, cause),
        None => lifter,
    }
}

fn clean() -> AthleteData {
    lifting(athlete("Clara", "Clean"), ["30", "80", "120", "180"])
}

fn absent() -> AthleteData {
    thrown_out(athlete("Noe", "Absent"), None)
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn omits_rank_when_disqualified(pool: PgPool) {
    import(
        &pool,
        competition(
            "test-competition",
            vec![men_80(vec![disqualified(), clean()])],
        ),
    )
    .await;

    let detail = CompetitionRepository::new(&pool)
        .find_by_slug_detailed("test-competition")
        .await
        .unwrap();

    let places: Vec<(&str, Option<i32>)> = detail.categories[0]
        .participants
        .iter()
        .map(|p| (p.athlete.last_name.as_str(), p.rank))
        .collect();

    assert_eq!(
        places,
        vec![("Clean", Some(1)), ("Disqualified", None)],
        "the biggest squat was in a thrown-out result, so the win belongs to the lifter behind it"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn marks_disqualified_results_on_boards(pool: PgPool) {
    import(
        &pool,
        competition(
            "test-competition",
            vec![men_80(vec![disqualified(), clean()])],
        ),
    )
    .await;

    let filter = RankingFilter {
        by: Filters::default(),
        name: None,
        movement: RankingMovement::Squat,
        direction: SortDirection::Desc,
        event: osl_domain::FULL_EVENT.to_string(),
        offset: 0,
        limit: 50,
    };
    let (rows, _) = RankingRepository::new(&pool)
        .get_global_ranking(&filter)
        .await
        .unwrap();
    let statuses: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.last_name.as_str(),
                row.status,
                row.status_reason.as_deref(),
            )
        })
        .collect();

    assert_eq!(
        statuses,
        vec![
            (
                "Disqualified",
                AthleteStatus::Disqualified,
                Some("Bombed the muscle-up")
            ),
            ("Clean", AthleteStatus::Competed, None),
        ],
        "a board row says when its result was thrown out, and why"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn ranks_successful_lifts_even_when_disqualified(pool: PgPool) {
    import(
        &pool,
        competition(
            "test-competition",
            vec![men_80(vec![disqualified(), clean()])],
        ),
    )
    .await;

    let (names, count) = board(&pool, RankingMovement::Total).await;
    assert_eq!(names, vec!["Clean"], "a thrown-out total is not a total");
    assert_eq!(count, 1, "the count has to agree with the rows");

    let (names, count) = board(&pool, RankingMovement::Squat).await;
    assert_eq!(
        names,
        vec!["Disqualified", "Clean"],
        "bombing the muscle-up does not undo a valid squat"
    );
    assert_eq!(count, 2);

    let (names, _) = board(&pool, RankingMovement::Muscleup).await;
    assert_eq!(
        names,
        vec!["Clean"],
        "the bombed movement itself never ranks"
    );

    let (names, _) = board(&pool, RankingMovement::Ris).await;
    assert!(!names.contains(&"Disqualified".to_owned()));
}

/// Regression: a lifter disqualified for missing the weight class made every
/// lift, and still showed up first on the movement boards (Ace Cup 2025).
#[sqlx::test(migrations = "../osl_db/migrations")]
async fn drops_every_lift_when_the_whole_result_is_thrown_out(pool: PgPool) {
    for cause in [
        Some(DisqualifiedFor::Bodyweight),
        Some(DisqualifiedFor::Conduct),
        None,
    ] {
        sqlx::query("TRUNCATE competitions CASCADE")
            .execute(&pool)
            .await
            .unwrap();
        import(
            &pool,
            competition(
                "test-competition",
                vec![men_80(vec![ruled_out(cause), clean()])],
            ),
        )
        .await;

        for movement in MOVEMENT_BOARDS
            .into_iter()
            .chain([RankingMovement::Total, RankingMovement::Ris])
        {
            let (names, count) = board(&pool, movement).await;
            assert_eq!(
                names,
                vec!["Clean"],
                "{cause:?}: nothing of the result stands on the {movement:?} board"
            );
            assert_eq!(count, 1, "{cause:?}: the {movement:?} count agrees");
        }

        let athlete_id: uuid::Uuid =
            sqlx::query_scalar("SELECT athlete_id FROM athletes WHERE last_name = 'Overweight'")
                .fetch_one(&pool)
                .await
                .unwrap();
        let standings = RankingRepository::new(&pool)
            .get_athlete_metric_standings_stored(athlete_id)
            .await
            .unwrap();
        assert!(
            standings.is_empty(),
            "{cause:?}: the profile shows no standing either, got {standings:?}"
        );
    }
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn keeps_records_from_a_bombed_result(pool: PgPool) {
    import(
        &pool,
        competition("test-competition", vec![men_80(vec![disqualified()])]),
    )
    .await;

    let detail = AthleteRepository::new(&pool)
        .find_by_slug_detailed("dan-disqualified")
        .await
        .unwrap();

    let records: Vec<(Movement, Decimal)> = detail
        .personal_records
        .iter()
        .map(|record| (record.movement_name, record.max_weight))
        .collect();
    assert_eq!(
        records,
        vec![
            (Movement::PullUp, Decimal::from(90)),
            (Movement::Dips, Decimal::from(130)),
            (Movement::Squat, Decimal::from(200)),
        ],
        "the lifts he made stand, as USA Streetlifting 2.3(E) allows"
    );
    assert!(
        detail.personal_records.iter().all(|r| r.record.is_some()),
        "alone in his class, each of them is also the record"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn excludes_thrown_out_results_from_records(pool: PgPool) {
    import(
        &pool,
        competition(
            "test-competition",
            vec![men_80(vec![ruled_out(Some(DisqualifiedFor::Bodyweight))])],
        ),
    )
    .await;

    let detail = AthleteRepository::new(&pool)
        .find_by_slug_detailed("hugo-overweight")
        .await
        .unwrap();

    assert!(
        detail.personal_records.is_empty(),
        "his 200 kg squat happened, but he missed the weight class, so it sets no record"
    );
    assert_eq!(
        detail.competitions.len(),
        1,
        "the result itself stays on his page"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn omits_total_when_no_lifts_succeed(pool: PgPool) {
    import(
        &pool,
        competition("test-competition", vec![men_80(vec![clean(), absent()])]),
    )
    .await;

    let detail = CompetitionRepository::new(&pool)
        .find_by_slug_detailed("test-competition")
        .await
        .unwrap();

    let totals: Vec<(&str, Option<Decimal>)> = detail.categories[0]
        .participants
        .iter()
        .map(|p| (p.athlete.last_name.as_str(), p.total))
        .collect();

    assert_eq!(
        totals,
        vec![("Clean", Some(Decimal::from(410))), ("Absent", None)],
        "no lifts at all is an absence, which must not read as a total of zero"
    );
}
