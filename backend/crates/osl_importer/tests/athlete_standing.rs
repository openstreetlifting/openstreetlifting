use osl_db::params::{RankingBy, RankingFilter, RankingMovement, SortDirection};
use osl_db::projections::ranking::AthleteMetricStandingRow;
use osl_db::repository::ranking::RankingRepository;
use osl_domain::{Gender, Movement};
use osl_importer::canonical::models::{AthleteData, CanonicalFormat};
use sqlx::PgPool;
use uuid::Uuid;

mod common;

use common::{athlete, category, from, import, lifting, men_80, open_category, weighing};

async fn a_board(pool: &PgPool) {
    import(
        pool,
        common::competition(
            "worlds",
            vec![men_80(vec![
                weighing(
                    lifting(athlete("Best", "French"), ["60", "90", "110", "180"]),
                    "80",
                ),
                weighing(
                    lifting(athlete("Second", "French"), ["40", "70", "90", "150"]),
                    "80",
                ),
                weighing(
                    from(
                        lifting(athlete("Only", "Italian"), ["50", "80", "100", "160"]),
                        "IT",
                    ),
                    "80",
                ),
            ])],
        ),
    )
    .await;
}

async fn athlete_id(pool: &PgPool, last_name: &str) -> Uuid {
    sqlx::query_scalar("SELECT athlete_id FROM athletes WHERE last_name = $1")
        .bind(last_name)
        .fetch_one(pool)
        .await
        .expect("the imported athlete should exist")
}

async fn standings(pool: &PgPool, last_name: &str) -> Vec<AthleteMetricStandingRow> {
    RankingRepository::new(pool)
        .get_athlete_metric_standings(athlete_id(pool, last_name).await)
        .await
        .expect("standings should succeed")
}

fn metric(
    standings: &[AthleteMetricStandingRow],
    wanted: RankingMovement,
) -> &AthleteMetricStandingRow {
    standings
        .iter()
        .find(|standing| standing.metric == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} should be ranked"))
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn returns_rank_and_field_size(pool: PgPool) {
    a_board(&pool).await;

    let standings = standings(&pool, "French").await;
    let standing = metric(&standings, RankingMovement::Ris);

    assert_eq!(standing.global_place, 1);
    assert_eq!(standing.global_field, 3, "everyone with a RIS score");
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn ranks_within_country(pool: PgPool) {
    a_board(&pool).await;
    let standings = standings(&pool, "Italian").await;
    let italian = metric(&standings, RankingMovement::Ris);

    assert_eq!(italian.global_place, 2, "second best RIS score overall");
    assert_eq!(italian.country.as_deref(), Some("IT"));
    assert_eq!(
        (italian.country_place, italian.country_field),
        (1, 1),
        "the only Italian on the board is first of one"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn returns_standings_for_all_metrics(pool: PgPool) {
    a_board(&pool).await;
    let standings = standings(&pool, "Italian").await;

    assert_eq!(standings.len(), 6, "RIS, total and each MPDS movement");

    let total = metric(&standings, RankingMovement::Total);
    assert_eq!(total.value.to_string(), "390");
    assert_eq!((total.global_place, total.global_field), (2, 3));
    assert_eq!((total.country_place, total.country_field), (1, 1));

    let muscleup = metric(&standings, RankingMovement::Muscleup);
    assert_eq!(muscleup.value.to_string(), "50");
    assert_eq!((muscleup.global_place, muscleup.global_field), (2, 3));
    assert_eq!((muscleup.country_place, muscleup.country_field), (1, 1));
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn ranks_only_contested_movements(pool: PgPool) {
    let mut half: CanonicalFormat = common::competition(
        "half-event",
        vec![men_80(vec![two_lifts(athlete("No", "Score"))])],
    );
    half.movements = vec![Movement::MuscleUp, Movement::PullUp];
    import(&pool, half).await;

    let metrics = standings(&pool, "Score").await;
    assert_eq!(
        metrics
            .iter()
            .map(|standing| standing.metric.as_str())
            .collect::<Vec<_>>(),
        vec!["muscleup", "pullup"],
        "individual lifts rank across partial events, but their total and RIS do not"
    );
}

fn two_lifts(lifter: AthleteData) -> AthleteData {
    common::attempts(
        common::attempts(lifter, Movement::MuscleUp, &[("40", true)]),
        Movement::PullUp,
        &[("60", true)],
    )
}

async fn two_classes(pool: &PgPool) {
    a_board(pool).await;
    import(
        pool,
        common::competition(
            "lighter",
            vec![category(
                osl_domain::WeightClassSlug::M66,
                vec![weighing(
                    lifting(athlete("Lighter", "Class"), ["55", "85", "105", "175"]),
                    "66",
                )],
            )],
        ),
    )
    .await;
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn ranks_metrics_within_weight_class(pool: PgPool) {
    two_classes(&pool).await;
    let heavier = standings(&pool, "French").await;
    let heavier_total = metric(&heavier, RankingMovement::Total);
    assert_eq!(
        (heavier_total.global_place, heavier_total.global_field),
        (1, 3),
        "the lighter class is excluded"
    );
    let heavier_ris = metric(&heavier, RankingMovement::Ris);
    assert_eq!(
        heavier_ris.global_field, 4,
        "RIS still compares every weight class"
    );

    let lighter = standings(&pool, "Class").await;
    let lighter_total = metric(&lighter, RankingMovement::Total);
    assert_eq!(
        (lighter_total.global_place, lighter_total.global_field),
        (1, 1),
        "an athlete alone in their class is first of one"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn separates_metric_standings_by_gender(pool: PgPool) {
    let mut woman = athlete("Strong", "Woman");
    woman.gender = Gender::F;

    import(
        &pool,
        common::competition(
            "open-classes",
            vec![
                open_category(
                    Gender::M,
                    "80",
                    vec![weighing(
                        lifting(athlete("Comparable", "Man"), ["20", "30", "40", "50"]),
                        "81",
                    )],
                ),
                open_category(
                    Gender::F,
                    "80",
                    vec![weighing(lifting(woman, ["40", "60", "80", "100"]), "81")],
                ),
            ],
        ),
    )
    .await;

    for last_name in ["Man", "Woman"] {
        let standings = standings(&pool, last_name).await;
        let total = metric(&standings, RankingMovement::Total);
        assert_eq!(
            (total.global_place, total.global_field),
            (1, 1),
            "{last_name} only ranks against the same sex"
        );

        let ris = metric(&standings, RankingMovement::Ris);
        assert_eq!(
            (ris.global_field, ris.country_field),
            (2, 2),
            "RIS remains global across sex in both scopes"
        );
    }
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn ranks_within_selected_class(pool: PgPool) {
    two_classes(&pool).await;
    let heavier = standings(&pool, "French").await;
    let heavier = metric(&heavier, RankingMovement::Total);

    assert_eq!(
        (heavier.global_place, heavier.global_field),
        (1, 3),
        "three lifters in the class, the lighter one is not one of them"
    );

    let lighter = standings(&pool, "Class").await;
    let lighter = metric(&lighter, RankingMovement::Total);

    assert_eq!(
        (lighter.global_place, lighter.global_field),
        (1, 1),
        "alone in his own class, whatever he totalled"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn ranks_within_selected_class_and_country(pool: PgPool) {
    two_classes(&pool).await;

    let italian = standings(&pool, "Italian").await;
    let italian = metric(&italian, RankingMovement::Total);

    assert_eq!(italian.global_place, 2, "second best total in the class");
    assert_eq!(
        (italian.country_place, italian.country_field),
        (1, 1),
        "the only Italian in that class"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn counts_all_athletes_in_class(pool: PgPool) {
    a_board(&pool).await;
    import(
        &pool,
        common::competition(
            "moved-up",
            vec![category(
                osl_domain::WeightClassSlug::M66,
                vec![weighing(
                    lifting(athlete("Moved", "Up"), ["30", "60", "80", "120"]),
                    "66",
                )],
            )],
        ),
    )
    .await;
    let mut later = common::competition(
        "moved-up-heavier",
        vec![men_80(vec![weighing(
            lifting(athlete("Moved", "Up"), ["45", "75", "95", "155"]),
            "80",
        )])],
    );
    later.competition.start_date = chrono::NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();
    later.competition.end_date = later.competition.start_date;
    import(&pool, later).await;

    let standings = standings(&pool, "Up").await;
    let standing = metric(&standings, RankingMovement::Total);

    assert_eq!(
        standing.global_field, 4,
        "the latest MPDS class, counting everyone who has lifted in it"
    );
    assert_eq!(
        standing.global_place, 3,
        "370 sits behind the two bigger totals in that class"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn matches_leaderboards_when_results_tie(pool: PgPool) {
    import(
        &pool,
        common::competition(
            "tied",
            // Bodyweights run against import order, so the tie-break can't
            // pass by falling back to athlete order.
            vec![men_80(vec![
                weighing(
                    lifting(athlete("Alice", "French"), ["40", "60", "80", "120"]),
                    "79",
                ),
                from(
                    weighing(
                        lifting(athlete("Bella", "Italian"), ["40", "60", "80", "120"]),
                        "76",
                    ),
                    "IT",
                ),
                weighing(
                    lifting(athlete("Clara", "French"), ["40", "60", "80", "120"]),
                    "78",
                ),
                from(
                    weighing(
                        lifting(athlete("Diana", "Italian"), ["40", "60", "80", "120"]),
                        "75",
                    ),
                    "IT",
                ),
            ])],
        ),
    )
    .await;
    let repo = RankingRepository::new(&pool);
    for movement in RankingMovement::ALL {
        for country in [None, Some("FR"), Some("IT")] {
            let filter = RankingFilter {
                by: [
                    (movement != RankingMovement::Ris)
                        .then_some(RankingBy::Sex(osl_domain::Gender::M)),
                    (movement != RankingMovement::Ris).then(|| {
                        RankingBy::Class(osl_domain::WeightClass::UpTo(common::decimal("80")))
                    }),
                    country.map(|country| RankingBy::Country(country.to_string())),
                ]
                .into_iter()
                .flatten()
                .collect(),
                name: None,
                movement,
                direction: SortDirection::Desc,
                event: osl_domain::FULL_EVENT.to_string(),
                offset: 0,
                limit: 50,
            };
            let (rows, field) = repo.get_global_ranking(&filter).await.unwrap();
            let expected: Vec<&str> = ["Diana", "Bella", "Clara", "Alice"]
                .into_iter()
                .filter(|name| match country {
                    Some("FR") => ["Clara", "Alice"].contains(name),
                    Some(_) => ["Diana", "Bella"].contains(name),
                    None => true,
                })
                .collect();
            assert_eq!(
                rows.iter()
                    .map(|row| row.first_name.as_str())
                    .collect::<Vec<_>>(),
                expected,
                "{movement:?} ties go to the lighter athlete"
            );
            for row in rows {
                let live = repo
                    .get_athlete_metric_standings(row.athlete_id)
                    .await
                    .unwrap();
                let stored = repo
                    .get_athlete_metric_standings_stored(row.athlete_id)
                    .await
                    .unwrap();
                for (source, standings) in [("live", live), ("stored", stored)] {
                    let standing = metric(&standings, movement);
                    let actual = if country.is_some() {
                        (standing.country_place, standing.country_field)
                    } else {
                        (standing.global_place, standing.global_field)
                    };
                    assert_eq!(
                        actual,
                        (row.rank, field),
                        "{movement:?} {source} card must match its board"
                    );
                }
            }
        }
    }
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn total_uses_best_result_in_latest_mpds_category(pool: PgPool) {
    import(
        &pool,
        common::competition(
            "earlier-light",
            vec![category(
                osl_domain::WeightClassSlug::M66,
                vec![weighing(
                    lifting(athlete("Moving", "Target"), ["40", "80", "120", "200"]),
                    "66",
                )],
            )],
        ),
    )
    .await;
    let mut later = common::competition(
        "later-heavy",
        vec![men_80(vec![
            lifting(athlete("Moving", "Target"), ["30", "60", "90", "120"]),
            lifting(athlete("Ahead", "Rival"), ["40", "60", "90", "120"]),
        ])],
    );
    later.competition.start_date = chrono::NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();
    later.competition.end_date = later.competition.start_date;
    import(&pool, later).await;

    let rows = standings(&pool, "Target").await;
    let total = metric(&rows, RankingMovement::Total);
    assert_eq!(total.weight_class_max, Some(common::decimal("80")));
    assert_eq!(total.value, common::decimal("300"));
    assert_eq!((total.global_place, total.global_field), (2, 2));
    assert_eq!(
        metric(&rows, RankingMovement::Pullup).weight_class_max,
        Some(common::decimal("66")),
        "other metrics keep their best-result category"
    );
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn uses_latest_class_when_results_tie(pool: PgPool) {
    let lifter = || lifting(athlete("Moving", "Class"), ["40", "60", "80", "120"]);
    import(
        &pool,
        common::competition(
            "earlier",
            vec![category(
                osl_domain::WeightClassSlug::M66,
                vec![weighing(lifter(), "66")],
            )],
        ),
    )
    .await;
    let mut later = common::competition("later", vec![men_80(vec![lifter()])]);
    later.competition.start_date = chrono::NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();
    later.competition.end_date = later.competition.start_date;
    import(&pool, later).await;

    let standings = standings(&pool, "Class").await;
    for movement in RankingMovement::ALL
        .into_iter()
        .filter(|m| *m != RankingMovement::Ris)
    {
        let standing = metric(&standings, movement);
        assert_eq!(
            standing.weight_class_max,
            Some(common::decimal("80")),
            "{movement:?}"
        );
        assert_eq!((standing.global_place, standing.global_field), (1, 1));
    }
}
