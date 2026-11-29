CREATE OR REPLACE VIEW participant_standings AS
SELECT participant_id, competition_id, place::int AS rank
FROM competition_participants
WHERE place IS NOT NULL;
