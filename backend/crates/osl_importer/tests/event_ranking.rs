use osl_db::filter::Filters;
use osl_db::params::{RankingFilter, RankingMovement, SortDirection};
use osl_db::repository::ranking::RankingRepository;
use osl_domain::Movement;
use osl_importer::canonical::models::{AthleteData, CanonicalFormat};
use sqlx::PgPool;

mod common;

use common::{attempts, import, lifting, men_80};

fn athlete(first: &str, last: &str, lifts: Vec<(Movement, &str)>) -> AthleteData {
    lifts.into_iter().fold(
        common::athlete(first, last),
        |lifter, (movement, weight)| attempts(lifter, movement, &[(weight, true)]),
    )
}

fn competition(slug: &str, movements: &[Movement], athletes: Vec<AthleteData>) -> CanonicalFormat {
    let mut canonical = common::competition(slug, vec![men_80(athletes)]);
    canonical.movements = movements.to_vec();
    canonical
}

const ALL_FOUR: &[Movement] = &Movement::ALL;

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn breaks_total_ties_by_lower_bodyweight(pool: PgPool) {
    import(
        &pool,
        competition(
            "tied-totals",
            ALL_FOUR,
            vec![
                common::weighing(mpds_athlete("Ada", "Heavier", "50"), "79"),
                common::weighing(mpds_athlete("Grace", "Lighter", "50"), "75"),
                common::weighing(mpds_athlete("Alan", "Highest", "55"), "80"),
            ],
        ),
    )
    .await;

    for (direction, expected) in [
        (SortDirection::Desc, vec!["Highest", "Lighter", "Heavier"]),
        (SortDirection::Asc, vec!["Lighter", "Heavier", "Highest"]),
    ] {
        let mut sorted = filter(RankingMovement::Total);
        sorted.direction = direction;
        let (rows, total) = RankingRepository::new(&pool)
            .get_global_ranking(&sorted)
            .await
            .unwrap();
        assert_eq!(total, 3);
        assert_eq!(
            rows.iter()
                .map(|row| row.last_name.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            rows.iter().map(|row| row.rank).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn breaks_every_tie_by_bodyweight_then_date(pool: PgPool) {
    // Athlete ids run opposite to the expected order, so falling back to
    // athlete order instead of the tie-break would fail every assertion.
    for (id, first, last) in [
        (1, "Ada", "Heavier"),
        (2, "Alan", "Later"),
        (3, "Grace", "Lighter"),
    ] {
        sqlx::query(
            "INSERT INTO athletes (athlete_id, first_name, last_name, gender, country, slug, match_key)
             VALUES ($1, $2, $3, 'M', 'FR', $4, $5)",
        )
        .bind(uuid::Uuid::from_u128(id))
        .bind(first)
        .bind(last)
        .bind(format!("{}-{}", first.to_lowercase(), last.to_lowercase()))
        .bind(osl_domain::NormalizedAthleteName::new(first, last).match_name())
        .execute(&pool)
        .await
        .unwrap();
    }

    import(
        &pool,
        competition(
            "earlier-meet",
            ALL_FOUR,
            vec![
                common::weighing(mpds_athlete("Ada", "Heavier", "50"), "79"),
                common::weighing(mpds_athlete("Grace", "Lighter", "50"), "75"),
            ],
        ),
    )
    .await;
    let mut later = competition(
        "later-meet",
        ALL_FOUR,
        vec![common::weighing(mpds_athlete("Alan", "Later", "50"), "75")],
    );
    later.competition.start_date = chrono::NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
    later.competition.end_date = later.competition.start_date;
    import(&pool, later).await;

    for movement in [
        RankingMovement::Muscleup,
        RankingMovement::Pullup,
        RankingMovement::Dips,
        RankingMovement::Squat,
        RankingMovement::Total,
    ] {
        for direction in [SortDirection::Desc, SortDirection::Asc] {
            let mut sorted = filter(movement);
            sorted.direction = direction;
            let (rows, _) = RankingRepository::new(&pool)
                .get_global_ranking(&sorted)
                .await
                .unwrap();
            assert_eq!(
                rows.iter()
                    .map(|row| row.last_name.as_str())
                    .collect::<Vec<_>>(),
                vec!["Lighter", "Later", "Heavier"],
                "{movement:?} {direction:?}: lighter first, then the earlier meet"
            );
        }
    }
}

fn mpds_athlete(first: &str, last: &str, muscleup: &str) -> AthleteData {
    lifting(common::athlete(first, last), [muscleup, "90", "100", "150"])
}

fn filter(movement: RankingMovement) -> RankingFilter {
    RankingFilter {
        by: Filters::default(),
        name: None,
        movement,
        direction: SortDirection::Desc,
        event: osl_domain::FULL_EVENT.to_string(),
        offset: 0,
        limit: 50,
    }
}

async fn rank(pool: &PgPool, movement: RankingMovement) -> (Vec<String>, i64) {
    let (rows, total) = RankingRepository::new(pool)
        .get_global_ranking(&filter(movement))
        .await
        .expect("ranking should succeed");

    (rows.into_iter().map(|row| row.last_name).collect(), total)
}

async fn seed_both_events(pool: &PgPool) {
    import(
        pool,
        competition(
            "mpds-competition",
            ALL_FOUR,
            vec![mpds_athlete("Ada", "Mpds", "50")],
        ),
    )
    .await;

    import(
        pool,
        competition(
            "muscle-up-only",
            &[Movement::MuscleUp],
            vec![athlete(
                "Grace",
                "Specialist",
                vec![(Movement::MuscleUp, "70")],
            )],
        ),
    )
    .await;
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn records_contested_movements(pool: PgPool) {
    seed_both_events(&pool).await;

    let events: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT slug, event_code FROM competitions ORDER BY slug")
            .fetch_all(&pool)
            .await
            .unwrap();

    assert_eq!(
        events,
        vec![
            ("mpds-competition".to_string(), Some("MPDS".to_string())),
            ("muscle-up-only".to_string(), Some("M".to_string())),
        ]
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn normalizes_event_order_before_scoring(pool: PgPool) {
    let mut canonical = competition(
        "reordered-event",
        ALL_FOUR,
        vec![mpds_athlete("Ada", "Mpds", "50")],
    );
    canonical.movements.reverse();
    import(&pool, canonical).await;

    let (event, source): (String, String) = sqlx::query_as(
        "SELECT c.event_code, cp.ris_source
         FROM competitions c
         JOIN competition_participants cp USING (competition_id)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(event, "MPDS");
    assert_eq!(source, "computed");
    assert_eq!(
        rank(&pool, RankingMovement::Total).await,
        (vec!["Mpds".into()], 1)
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn excludes_partial_events_from_full_event_totals(pool: PgPool) {
    seed_both_events(&pool).await;

    let (names, total) = rank(&pool, RankingMovement::Total).await;

    assert_eq!(names, vec!["Mpds"], "only the MPDS total ranks");
    assert_eq!(total, 1, "the count must match the rows, not overcount");
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn ranks_single_movements_across_events(pool: PgPool) {
    seed_both_events(&pool).await;

    let (names, total) = rank(&pool, RankingMovement::Muscleup).await;

    assert_eq!(names, vec!["Specialist", "Mpds"]);
    assert_eq!(total, 2);
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn preserves_uncontested_movements_as_absent(pool: PgPool) {
    seed_both_events(&pool).await;

    let (names, total) = rank(&pool, RankingMovement::Squat).await;

    assert_eq!(
        names,
        vec!["Mpds"],
        "the muscle-up specialist never squatted, so they are excluded rather than ranked at zero"
    );
    assert_eq!(total, 1);

    let (rows, _) = RankingRepository::new(&pool)
        .get_global_ranking(&filter(RankingMovement::Muscleup))
        .await
        .unwrap();
    let specialist = rows
        .iter()
        .find(|row| row.last_name == "Specialist")
        .unwrap();
    assert!(specialist.squat.is_none(), "absent, not zero");
    assert!(specialist.muscleup.is_some());
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn omits_computed_ris_for_partial_events(pool: PgPool) {
    seed_both_events(&pool).await;

    let scores: Vec<(String, Option<rust_decimal::Decimal>)> = sqlx::query_as(
        "SELECT c.slug, cp.ris_score
         FROM competition_participants cp
         JOIN competitions c USING (competition_id)
         ORDER BY c.slug",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert!(scores[0].1.is_some(), "the MPDS competition is scored");
    assert!(
        scores[1].1.is_none(),
        "a one-movement total measured against an MPDS benchmark would be meaningless"
    );

    let editions: Vec<Option<i32>> =
        sqlx::query_scalar("SELECT ris_edition FROM competition_participants ORDER BY ris_edition")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        editions,
        vec![Some(2026), None],
        "a score names its edition and an unscored row names none"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn preserves_three_movement_events(pool: PgPool) {
    import(
        &pool,
        competition(
            "three-lift-competition",
            &[Movement::MuscleUp, Movement::PullUp, Movement::Dips],
            vec![athlete(
                "Alan",
                "Threelift",
                vec![
                    (Movement::MuscleUp, "60"),
                    (Movement::PullUp, "95"),
                    (Movement::Dips, "110"),
                ],
            )],
        ),
    )
    .await;

    let event: Option<String> = sqlx::query_scalar("SELECT event_code FROM competitions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(event, Some("MPD".to_string()));

    let (names, _) = rank(&pool, RankingMovement::Total).await;
    assert!(names.is_empty(), "265 kg over three lifts is not a total");
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn updates_event_when_movements_are_removed(pool: PgPool) {
    import(
        &pool,
        competition(
            "shrinking-competition",
            ALL_FOUR,
            vec![mpds_athlete("Ada", "Mpds", "50")],
        ),
    )
    .await;

    import(
        &pool,
        competition(
            "shrinking-competition",
            &[Movement::MuscleUp, Movement::PullUp, Movement::Dips],
            vec![athlete(
                "Ada",
                "Mpds",
                vec![
                    (Movement::MuscleUp, "50"),
                    (Movement::PullUp, "90"),
                    (Movement::Dips, "100"),
                ],
            )],
        ),
    )
    .await;

    let event: Option<String> = sqlx::query_scalar("SELECT event_code FROM competitions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(event, Some("MPD".to_string()), "the event follows the file");

    let (names, _) = rank(&pool, RankingMovement::Total).await;
    assert!(names.is_empty(), "and it leaves the MPDS board");
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn filters_global_totals_by_event(pool: PgPool) {
    import(
        &pool,
        competition(
            "classic-meet",
            &[Movement::PullUp, Movement::Dips],
            vec![athlete(
                "Ana",
                "Classic",
                vec![(Movement::PullUp, "60"), (Movement::Dips, "80")],
            )],
        ),
    )
    .await;

    let (rows, _) = rank(&pool, RankingMovement::Total).await;
    assert!(
        rows.is_empty(),
        "a Classic total has no place on the MPDS board"
    );
}
