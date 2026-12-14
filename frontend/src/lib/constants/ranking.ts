export const FULL_EVENT = 'MPDS';

/** Mirrors `osl_domain::is_full_event`: partial-event totals and RIS aren't comparable with MPDS ones. */
export function isFullEvent(event: string | null | undefined): boolean {
  return event === FULL_EVENT;
}

export const RANKING_LIFTS = [
  { value: 'muscleup', label: 'Muscle Up' },
  { value: 'pullup', label: 'Pull Up' },
  { value: 'dips', label: 'Dips' },
  { value: 'squat', label: 'Squat' },
] as const;

export const RANKING_SORTS = [
  { value: 'total', label: 'Total' },
  { value: 'ris', label: 'RIS' },
  ...RANKING_LIFTS,
] as const;

export const RANKING_GENDERS = [
  { value: null, label: 'All Sex' },
  { value: 'M', label: 'Men' },
  { value: 'F', label: 'Women' },
] as const;

/**
 * Where a competition's RIS came from, or null when no athlete has one.
 * A meet can carry both sources and is reported when none were recomputed.
 */
export type RisProvenance = 'recomputed' | 'reported';

type RisShape = {
  categories: { participants: { ris_score?: string | null; ris_source?: string | null }[] }[];
};

export function risProvenance(competition: RisShape): RisProvenance | null {
  let hasReported = false;
  for (const category of competition.categories) {
    for (const participant of category.participants) {
      if (participant.ris_score == null) continue;
      if (participant.ris_source !== 'reported') return 'recomputed';
      hasReported = true;
    }
  }
  return hasReported ? 'reported' : null;
}
