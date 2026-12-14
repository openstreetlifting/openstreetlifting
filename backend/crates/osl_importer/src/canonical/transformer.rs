use super::models::{
    AthleteData, AttemptData, BodyweightSource, CanonicalFormat, CategoryData, FederationData,
    LiftData,
};
use crate::{ImporterError, Result};
use osl_domain::{Edition, Movement, NativeScript, NormalizedAthleteName};
use rust_decimal::Decimal;
use sqlx::PgPool;
use tracing::{debug, info};
use uuid::Uuid;

pub struct CanonicalTransformer<'a> {
    pool: &'a PgPool,
}

/// Every row the file just wrote, so anything else belonging to the
/// competition can be recognised as absent and removed.
#[derive(Default)]
struct ImportedFacts {
    participants: Vec<Uuid>,
    lifts: Vec<Uuid>,
    attempts: Vec<Uuid>,
}

#[derive(Clone, Copy)]
struct ContestKey {
    weight_class_id: Option<Uuid>,
    division_id: Option<Uuid>,
    gender: osl_domain::Gender,
    rank_by: Option<osl_domain::RankBy>,
}

impl<'a> CanonicalTransformer<'a> {
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }

    pub async fn import_to_database(&self, canonical: CanonicalFormat) -> Result<()> {
        self.import_batch(vec![canonical], false).await.map(|_| ())
    }

    pub async fn import_batch(
        &self,
        competitions: Vec<CanonicalFormat>,
        prune: bool,
    ) -> Result<crate::sync::SyncPlan> {
        super::validator::CanonicalValidator::validate_countries(&competitions)?;
        for canonical in &competitions {
            for category in &canonical.categories {
                for athlete in &category.athletes {
                    athlete
                        .validate_score_source(&canonical.movements)
                        .map_err(|reason| {
                            ImporterError::ValidationError(format!(
                                "{}: {reason}",
                                athlete.display_name()
                            ))
                        })?;
                }
            }
        }
        let mut tx = self.pool.begin().await?;
        // Serialize imports so concurrent batches cannot validate conflicting countries.
        sqlx::query("SELECT pg_advisory_xact_lock(426, 1)")
            .execute(&mut *tx)
            .await?;
        let total = competitions.len();
        for (index, canonical) in competitions.iter().enumerate() {
            info!(
                competition = %canonical.competition.slug,
                position = index + 1,
                total,
                "Competition import started"
            );
            self.import_competition(canonical, &mut tx).await?;
        }
        let plan = if prune {
            info!("Pruning started");
            let slugs: Vec<_> = competitions
                .iter()
                .map(|canonical| canonical.competition.slug.clone())
                .collect();
            crate::sync::CompetitionSync::purge(&slugs, &mut tx).await?
        } else {
            osl_db::services::athlete_country::refresh(&mut tx).await?;
            crate::sync::SyncPlan::default()
        };
        osl_db::services::athlete_standings::refresh(&mut tx).await?;
        osl_db::services::records::refresh(&mut tx).await?;
        tx.commit().await?;
        Ok(plan)
    }

    async fn import_competition(
        &self,
        canonical: &CanonicalFormat,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        let (competition_id, federation_id) = self.upsert_competition(canonical, tx).await?;

        self.upsert_competition_movements(competition_id, &canonical.movements, tx)
            .await?;

        let mut imported = ImportedFacts::default();
        let uses_reported_ris = canonical.uses_reported_ris();
        let is_full_event = Movement::ALL
            .iter()
            .all(|movement| canonical.movements.contains(movement));

        for category in &canonical.categories {
            let contest = self
                .resolve_contest(
                    category,
                    federation_id,
                    canonical.division_rank_by(category),
                    tx,
                )
                .await?;

            for athlete in &category.athletes {
                // Shorter events keep published scores even when bodyweight and total are known.
                let ranking_ris = athlete.reported_ris.filter(|_| {
                    athlete.status == osl_domain::AthleteStatus::Competed
                        && (uses_reported_ris
                            || (is_full_event
                                && (athlete.bodyweight.is_none() || athlete.total.is_none())))
                });
                self.import_athlete_performance(
                    athlete,
                    ranking_ris,
                    competition_id,
                    contest,
                    &mut imported,
                    tx,
                )
                .await?;
            }
        }

        self.prune_absent_facts(competition_id, canonical, &imported, tx)
            .await?;

        if is_full_event {
            debug!(%competition_id, "Competition RIS computation requested");
            self.compute_ris_for_competition(competition_id, tx).await?;
        } else {
            debug!(
                %competition_id,
                "RIS computation skipped; the event is not MPDS"
            );
        }

        Ok(())
    }

    /// A canonical file is the whole truth about its competition, so a row it
    /// no longer lists has been corrected away and must go. Only facts the
    /// competition owns are pruned: athletes, weight classes, divisions,
    /// movements and federations are shared between competitions and stay.
    ///
    /// Order matters. Participants go first and take their lifts and attempts
    /// with them through the foreign keys, which leaves the later
    /// statements looking only at the participants and lifts that survived.
    async fn prune_absent_facts(
        &self,
        competition_id: Uuid,
        canonical: &CanonicalFormat,
        imported: &ImportedFacts,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        let movement_names: Vec<String> = canonical
            .movements
            .iter()
            .map(|movement| movement.as_str().to_string())
            .collect();

        let movements = sqlx::query!(
            r#"
            DELETE FROM competition_movements
            WHERE competition_id = $1 AND movement_name <> ALL($2::text[])
            "#,
            competition_id,
            &movement_names
        )
        .execute(&mut **tx)
        .await?
        .rows_affected();

        let participants = sqlx::query!(
            r#"
            DELETE FROM competition_participants
            WHERE competition_id = $1 AND participant_id <> ALL($2::uuid[])
            "#,
            competition_id,
            &imported.participants
        )
        .execute(&mut **tx)
        .await?
        .rows_affected();

        let lifts = sqlx::query!(
            r#"
            DELETE FROM lifts
            WHERE participant_id = ANY($1::uuid[]) AND lift_id <> ALL($2::uuid[])
            "#,
            &imported.participants,
            &imported.lifts
        )
        .execute(&mut **tx)
        .await?
        .rows_affected();

        let attempts = sqlx::query!(
            r#"
            DELETE FROM attempts
            WHERE lift_id = ANY($1::uuid[]) AND attempt_id <> ALL($2::uuid[])
            "#,
            &imported.lifts,
            &imported.attempts
        )
        .execute(&mut **tx)
        .await?
        .rows_affected();

        if movements + participants + lifts + attempts > 0 {
            debug!(
                %competition_id,
                movements,
                participants,
                lifts,
                attempts,
                "Removed records absent from the file within the import transaction"
            );
        }

        Ok(())
    }

    async fn upsert_competition(
        &self,
        canonical: &CanonicalFormat,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<(Uuid, Uuid)> {
        let competition = &canonical.competition;
        let event_code: Option<String> = (!canonical.movements.is_empty()).then(|| {
            // Library callers may supply movements in a different order than files do.
            Movement::ALL
                .iter()
                .filter(|movement| canonical.movements.contains(movement))
                .map(osl_domain::Movement::code)
                .collect()
        });
        let federation_id = self
            .get_or_create_federation(&competition.federation, tx)
            .await?;

        let competition_id = sqlx::query_scalar!(
            r#"
            INSERT INTO competitions (name, slug, status, federation_id, start_date, end_date, city, region, country, rank_by, venue, event_code, series, score_name)
            VALUES ($1, $2, COALESCE($3, 'completed'), $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            ON CONFLICT (slug)
            DO UPDATE SET
                name = EXCLUDED.name,
                status = COALESCE($3, competitions.status),
                federation_id = EXCLUDED.federation_id,
                start_date = EXCLUDED.start_date,
                end_date = EXCLUDED.end_date,
                city = EXCLUDED.city,
                region = EXCLUDED.region,
                country = EXCLUDED.country,
                rank_by = EXCLUDED.rank_by,
                venue = EXCLUDED.venue,
                event_code = EXCLUDED.event_code,
                series = EXCLUDED.series,
                score_name = EXCLUDED.score_name
            RETURNING competition_id as "competition_id: Uuid"
            "#,
            competition.name,
            competition.slug,
            // A canonical file describes a competition that has happened. A status the
            // file does not state is unknown, so it must not overwrite one set
            // deliberately on a re-import.
            competition.status.map(|status| status.as_str()),
            federation_id,
            competition.start_date,
            competition.end_date,
            competition.city,
            competition.region,
            competition.country.as_str(),
            competition.rank_by.as_str(),
            competition.venue,
            event_code,
            competition.series,
            competition.score_name
        )
        .fetch_one(&mut **tx)
        .await?;

        Ok((competition_id, federation_id))
    }

    async fn get_or_create_federation(
        &self,
        federation: &FederationData,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<Uuid> {
        let existing = sqlx::query_scalar!(
            r#"SELECT federation_id as "federation_id: Uuid" FROM federations WHERE name = $1"#,
            federation.name
        )
        .fetch_optional(&mut **tx)
        .await?;

        if let Some(id) = existing {
            sqlx::query!(
                r#"
                UPDATE federations
                SET abbreviation = COALESCE($1, abbreviation),
                    country = COALESCE($2, country)
                WHERE federation_id = $3
                "#,
                federation.abbreviation,
                federation.country.map(|c| c.as_str().to_owned()),
                id
            )
            .execute(&mut **tx)
            .await?;

            return Ok(id);
        }

        let federation_id = sqlx::query_scalar!(
            r#"
            INSERT INTO federations (name, abbreviation, country)
            VALUES ($1, $2, $3)
            RETURNING federation_id as "federation_id: Uuid"
            "#,
            federation.name,
            federation.abbreviation,
            federation.country.map(|c| c.as_str().to_owned())
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| {
            ImporterError::TransformationError(format!("Failed to create federation: {e}"))
        })?;

        Ok(federation_id)
    }

    async fn upsert_competition_movements(
        &self,
        competition_id: Uuid,
        movements: &[Movement],
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        for movement in movements {
            sqlx::query!(
                r#"
                INSERT INTO competition_movements (competition_id, movement_name, display_order)
                VALUES ($1, $2, $3)
                ON CONFLICT (competition_id, movement_name)
                DO UPDATE SET
                    display_order = EXCLUDED.display_order
                "#,
                competition_id,
                movement.as_str(),
                i32::from(movement.display_order())
            )
            .execute(&mut **tx)
            .await?;
        }

        Ok(())
    }

    async fn resolve_weight_class(
        &self,
        category: &CategoryData,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<Option<Uuid>> {
        let (min, max) = category.bounds();

        if min.is_none() && max.is_none() {
            return Ok(None);
        }

        // The no-op SET is what makes RETURNING fire on an existing row.
        let weight_class_id = sqlx::query_scalar!(
            r#"
            INSERT INTO weight_classes (gender, min_kg, max_kg)
            VALUES ($1, $2, $3)
            ON CONFLICT ON CONSTRAINT weight_class_bounds_unique
            DO UPDATE SET gender = EXCLUDED.gender
            RETURNING weight_class_id as "weight_class_id: Uuid"
            "#,
            category.gender.as_str(),
            min,
            max
        )
        .fetch_one(&mut **tx)
        .await?;

        Ok(Some(weight_class_id))
    }

    async fn upsert_division(
        &self,
        federation_id: Uuid,
        name: &str,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<Uuid> {
        let division_id = sqlx::query_scalar!(
            r#"
            INSERT INTO divisions (federation_id, name)
            VALUES ($1, $2)
            ON CONFLICT ON CONSTRAINT division_name_unique_per_federation
            DO UPDATE SET name = EXCLUDED.name
            RETURNING division_id as "division_id: Uuid"
            "#,
            federation_id,
            name
        )
        .fetch_one(&mut **tx)
        .await?;

        Ok(division_id)
    }

    async fn resolve_contest(
        &self,
        category: &CategoryData,
        federation_id: Uuid,
        rank_by: Option<osl_domain::RankBy>,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<ContestKey> {
        let weight_class_id = self.resolve_weight_class(category, tx).await?;

        let division_id = match category.division.as_deref() {
            Some(division) => Some(self.upsert_division(federation_id, division, tx).await?),
            None => None,
        };

        Ok(ContestKey {
            weight_class_id,
            division_id,
            gender: category.gender,
            rank_by,
        })
    }

    async fn import_athlete_performance(
        &self,
        athlete: &AthleteData,
        ranking_ris: Option<Decimal>,
        competition_id: Uuid,
        contest: ContestKey,
        imported: &mut ImportedFacts,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        let athlete_id = self.upsert_athlete(athlete, tx).await?;
        let bodyweight_source = athlete.bodyweight_source().map(BodyweightSource::as_str);
        let reported_ris_edition = athlete.reported_ris_edition.map(osl_domain::Edition::year);

        let participant_id = sqlx::query_scalar!(
            r#"
            INSERT INTO competition_participants
                (competition_id, weight_class_id, division_id, athlete_id, bodyweight, status, status_reason, ris_score, ris_source,
                 bodyweight_source, reported_ris_score, reported_ris_edition, total, country, category_gender, age, rank_by, place, reported_score,
                 disqualified_for)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, CASE WHEN $8::numeric IS NULL THEN NULL ELSE 'reported' END, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
            ON CONFLICT (competition_id, weight_class_id, division_id, athlete_id, category_gender)
            DO UPDATE SET
                bodyweight = EXCLUDED.bodyweight,
                status = EXCLUDED.status,
                status_reason = EXCLUDED.status_reason,
                disqualified_for = EXCLUDED.disqualified_for,
                ris_score = EXCLUDED.ris_score,
                ris_source = EXCLUDED.ris_source,
                ris_edition = NULL,
                bodyweight_source = EXCLUDED.bodyweight_source,
                reported_ris_score = EXCLUDED.reported_ris_score,
                reported_ris_edition = EXCLUDED.reported_ris_edition,
                total = EXCLUDED.total,
                country = EXCLUDED.country,
                age = EXCLUDED.age,
                rank_by = EXCLUDED.rank_by,
                place = EXCLUDED.place,
                reported_score = EXCLUDED.reported_score
            RETURNING participant_id as "participant_id: Uuid"
            "#,
            competition_id,
            contest.weight_class_id,
            contest.division_id,
            athlete_id,
            athlete.bodyweight,
            athlete.status.as_str(),
            athlete.status_reason,
            ranking_ris,
            bodyweight_source,
            athlete.reported_ris,
            reported_ris_edition,
            athlete.total,
            athlete.country.map(|country| country.as_str().to_owned()),
            (contest.gender == osl_domain::Gender::Mx).then_some("MX"),
            athlete.age.map(|age| i16::from(age.get())),
            contest.rank_by.map(osl_domain::RankBy::as_str),
            athlete.place.map(|place| i16::from(place.get())),
            athlete.reported_score,
            athlete.disqualified_for.map(|cause| cause.as_str())
        )
        .fetch_one(&mut **tx)
        .await?;

        imported.participants.push(participant_id);

        for lift in &athlete.lifts {
            self.import_lift(participant_id, lift, imported, &mut *tx)
                .await?;
        }

        Ok(())
    }

    async fn upsert_athlete(
        &self,
        athlete: &AthleteData,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<Uuid> {
        let gender = athlete.gender.as_str();

        let script = athlete
            .native_name
            .as_deref()
            .and_then(NativeScript::detect);

        let normalized_name = NormalizedAthleteName::new(&athlete.first_name, &athlete.last_name);
        let match_key = normalized_name.match_name();
        let redacted = osl_domain::redaction::RedactedAthlete::from_match_key(&match_key).is_some();
        if redacted && athlete.native_name.is_some() {
            return Err(crate::ImporterError::ValidationError(
                "A redacted athlete cannot carry a NativeName".into(),
            ));
        }
        let (db_first_name, db_last_name) = normalized_name.as_database_tuple();

        // The folded name is what decides who this is. The stored name keeps
        // whatever spelling the file used, so the page shows the accents.
        let existing = sqlx::query_scalar!(
            r#"
            SELECT athlete_id as "athlete_id: Uuid" FROM athletes
            WHERE match_key = $1
              AND gender = $2
              AND disambiguation IS NOT DISTINCT FROM $3
            "#,
            match_key,
            gender,
            athlete.disambiguation
        )
        .fetch_optional(&mut **tx)
        .await?;

        let native_script = script.map(NativeScript::as_str);

        if let Some(id) = existing {
            sqlx::query!(
                r#"
                UPDATE athletes
                SET native_name = COALESCE($1, native_name),
                    native_script = COALESCE($2, native_script),
                    first_name = $4,
                    last_name = $5
                WHERE athlete_id = $3
                "#,
                athlete.native_name,
                native_script,
                id,
                db_first_name,
                db_last_name
            )
            .execute(&mut **tx)
            .await?;

            if redacted {
                sqlx::query("UPDATE athletes SET native_name = NULL, native_script = NULL, profile_picture_url = NULL WHERE athlete_id = $1")
                    .bind(id).execute(&mut **tx).await?;
                sqlx::query("DELETE FROM athlete_socials WHERE athlete_id = $1")
                    .bind(id)
                    .execute(&mut **tx)
                    .await?;
            }

            return Ok(id);
        }

        // Slugs come from the folded name, so a URL never carries an accent.
        // Only new athletes get one, so existing links do not move.
        let slug = self.generate_unique_slug(&match_key, &mut *tx).await?;

        let athlete_id = sqlx::query_scalar!(
            r#"
            INSERT INTO athletes (first_name, last_name, gender, country, slug, match_key, disambiguation, native_name, native_script)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING athlete_id as "athlete_id: Uuid"
            "#,
            db_first_name,
            db_last_name,
            gender,
            athlete.country.map(|country| country.as_str().to_owned()),
            slug,
            match_key,
            athlete.disambiguation,
            athlete.native_name,
            native_script
        )
        .fetch_one(&mut **tx)
        .await?;

        Ok(athlete_id)
    }

    async fn generate_unique_slug(
        &self,
        match_key: &str,
        tx: &mut sqlx::PgConnection,
    ) -> Result<String> {
        let base_slug = match_key
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<&str>>()
            .join("-");

        let base_slug = if base_slug.is_empty() {
            "athlete".to_string()
        } else {
            base_slug
        };

        let mut final_slug = base_slug.clone();
        let mut counter = 2;

        while sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM athletes WHERE slug = $1)",
            final_slug
        )
        .fetch_one(&mut *tx)
        .await?
        .unwrap_or(false)
        {
            final_slug = format!("{base_slug}-{counter}");
            counter += 1;
        }

        Ok(final_slug)
    }

    async fn import_lift(
        &self,
        participant_id: Uuid,
        lift: &LiftData,
        imported: &mut ImportedFacts,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        let max_weight = lift.best();

        let lift_id = sqlx::query_scalar!(
            r#"
            INSERT INTO lifts (participant_id, movement_name, max_weight)
            VALUES ($1, $2, $3)
            ON CONFLICT (participant_id, movement_name)
            DO UPDATE SET
                max_weight = EXCLUDED.max_weight,
                updated_at = CURRENT_TIMESTAMP
            RETURNING lift_id as "lift_id: Uuid"
            "#,
            participant_id,
            lift.movement.as_str(),
            max_weight
        )
        .fetch_one(&mut **tx)
        .await?;

        imported.lifts.push(lift_id);

        for attempt in lift.attempts.iter().flatten() {
            self.import_attempt(lift_id, attempt, imported, tx).await?;
        }

        Ok(())
    }

    async fn import_attempt(
        &self,
        lift_id: Uuid,
        attempt: &AttemptData,
        imported: &mut ImportedFacts,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        let attempt_id = sqlx::query_scalar!(
            r#"
            INSERT INTO attempts (lift_id, attempt_number, weight, is_successful, created_by)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (lift_id, attempt_number)
            DO UPDATE SET
                weight = EXCLUDED.weight,
                is_successful = EXCLUDED.is_successful,
                created_by = EXCLUDED.created_by
            RETURNING attempt_id as "attempt_id: Uuid"
            "#,
            lift_id,
            attempt.attempt_number,
            attempt.weight,
            attempt.is_successful,
            "Canonical Importer"
        )
        .fetch_one(&mut **tx)
        .await?;

        imported.attempts.push(attempt_id);

        Ok(())
    }

    /// Every competition is scored with the current formula, whatever year it was
    /// lifted, so one ranking never mixes two scales. Publishing a new edition
    /// means re-scoring the archive with `recompute-ris`.
    async fn compute_ris_for_competition(
        &self,
        competition_id: Uuid,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        let participants = osl_db::services::ris_computation::scorable_participants(
            &mut **tx,
            Some(competition_id),
        )
        .await?;

        let participant_count = participants.len();

        for participant in &participants {
            osl_db::services::ris_computation::score_participant(
                &mut **tx,
                participant,
                Edition::CURRENT,
            )
            .await?;
        }

        debug!(
            %competition_id,
            participants = participant_count,
            "RIS scores computed within the import transaction"
        );
        Ok(())
    }
}
