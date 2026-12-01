ALTER TABLE competition_participants
    ADD COLUMN place SMALLINT,
    ADD CONSTRAINT place_is_for_competed_results
        CHECK (place IS NULL OR (place > 0 AND status = 'competed'));

DROP VIEW participant_standings;

UPDATE competitions c
SET rank_by = 'total'
WHERE c.rank_by IS NULL;

ALTER TABLE competitions
    ADD COLUMN score_name TEXT,
    DROP CONSTRAINT competitions_rank_by_check,
    ADD CONSTRAINT competitions_rank_by_check CHECK (rank_by IN ('total', 'ris', 'score'));

ALTER TABLE competition_participants
    ADD COLUMN reported_score NUMERIC,
    DROP CONSTRAINT competition_participants_rank_by_check,
    ADD CONSTRAINT competition_participants_rank_by_check CHECK (rank_by IN ('total', 'ris', 'score'));
