import type { AthleteCompetitionSummary } from '#lib/types/athlete.js';
import type { Movement, RankingMetric } from '#lib/types/enums.js';
import { LIFTS, type Lift } from '#lib/constants/lift.js';

export function movementMetric(movement: Movement): RankingMetric {
  return LIFTS.find((lift) => lift.movement === movement)!.key;
}

export function competitionFocusQuery(metric: RankingMetric, athleteSlug?: string): string {
  const query = new URLSearchParams({ movement: metric });
  if (athleteSlug) query.set('athlete', athleteSlug);
  return query.toString();
}

export const MIN_CHARTED_MEETS = 2;

export interface MeetTotal {
  competition: AthleteCompetitionSummary;
  timestamp: number;
  total: number;
  lifts: { lift: Lift; value: number }[];
}

function meetTotal(competition: AthleteCompetitionSummary): MeetTotal | null {
  if (competition.status !== 'competed' || competition.event !== 'MPDS') return null;
  const timestamp = Date.parse(competition.competition_date);
  const total = Number(competition.total ?? NaN);
  if (!Number.isFinite(timestamp) || !Number.isFinite(total)) return null;
  const lifts = LIFTS.map((lift) => {
    const raw = competition.lifts.find(
      (entry) => entry.movement_name === lift.movement
    )?.best_weight;
    return { lift, value: raw == null ? NaN : Number(raw) };
  });
  if (lifts.some(({ value }) => !Number.isFinite(value))) return null;
  return { competition, timestamp, total, lifts };
}

export function meetTotals(competitions: AthleteCompetitionSummary[]): MeetTotal[] {
  const best = new Map<string, MeetTotal>();
  for (const competition of competitions) {
    const meet = meetTotal(competition);
    if (!meet) continue;
    const existing = best.get(competition.competition_id);
    if (!existing || meet.total > existing.total) best.set(competition.competition_id, meet);
  }
  return [...best.values()].sort(
    (a, b) =>
      a.timestamp - b.timestamp ||
      a.competition.competition_id.localeCompare(b.competition.competition_id)
  );
}
