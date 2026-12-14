-- A disqualification says the result does not stand, not why. The cause
-- decides what is left of it: a lifter who bombed one movement still made
-- every other lift, while one who missed the weight class or was ruled out
-- for conduct made none that count. NULL means the source gave no cause, and
-- such a result keeps nothing.

ALTER TABLE "competition_participants"
    ADD COLUMN "disqualified_for" TEXT;

ALTER TABLE "competition_participants"
    ADD CONSTRAINT "competition_participants_disqualified_for_check"
    CHECK ("disqualified_for" IN ('bombed', 'bodyweight', 'conduct'));

ALTER TABLE "competition_participants"
    ADD CONSTRAINT "only_a_disqualification_has_a_cause"
    CHECK ("disqualified_for" IS NULL OR "status" = 'disqualified');
