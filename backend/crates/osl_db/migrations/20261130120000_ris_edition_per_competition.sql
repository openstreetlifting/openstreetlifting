ALTER TABLE competitions
    ADD COLUMN ris_edition INTEGER;

ALTER TABLE competition_participants
    DROP CONSTRAINT reported_ris_edition_has_score,
    DROP CONSTRAINT recovered_bodyweight_has_evidence,
    DROP COLUMN reported_ris_edition,
    ADD CONSTRAINT recovered_bodyweight_has_evidence CHECK (
        bodyweight_source IS DISTINCT FROM 'recovered'
        OR (bodyweight IS NOT NULL AND reported_ris_score IS NOT NULL AND reported_ris_score > 0)
    );
