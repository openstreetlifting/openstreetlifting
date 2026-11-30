use osl_db::repository::competition::CompetitionRepository;
use osl_domain::RankBy;
use osl_importer::canonical::transformer::CanonicalTransformer;
use sqlx::PgPool;

mod common;

fn lifter(
    first: &str,
    bodyweight: &str,
    total: &str,
    published: Option<&str>,
) -> osl_importer::canonical::models::AthleteData {
    let mut athlete = common::athlete(first, "Lifter");
    athlete.bodyweight = Some(common::decimal(bodyweight));
    athlete.total = Some(common::decimal(total));
    athlete.reported_ris = published.map(common::decimal);
    athlete
}

#[sqlx::test(migrations = "../osl_db/migrations")]
async fn places_by_the_announced_place_over_any_score(pool: PgPool) {
    let mut heavy = lifter("Heavy", "100", "320", Some("900"));
    heavy.place = Some(2);
    let mut light = lifter("Light", "60", "300", Some("800"));
    light.place = Some(1);
    heavy.bodyweight = None;
    light.bodyweight = None;
    let mut canonical = common::competition("announced", vec![common::men_80(vec![heavy, light])]);
    canonical.competition.rank_by = Some(RankBy::Ris);
    CanonicalTransformer::new(&pool)
        .import_to_database(canonical)
        .await
        .unwrap();
    let detail = CompetitionRepository::new(&pool)
        .find_by_slug_detailed("announced")
        .await
        .unwrap();
    let placed: Vec<_> = detail.categories[0]
        .participants
        .iter()
        .map(|p| (p.athlete.first_name.clone(), p.rank))
        .collect();
    assert_eq!(
        placed,
        [("Light".to_owned(), Some(1)), ("Heavy".to_owned(), Some(2))]
    );
}
