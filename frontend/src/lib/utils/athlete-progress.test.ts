import { expect, it } from 'vitest';
import type { AthleteCompetitionSummary } from '#lib/types/athlete.js';
import { meetTotals } from './athlete-progress';

type Lifts = Record<string, string | null>;

function result(
  id: string,
  date: string,
  lifts: Lifts,
  overrides: Partial<AthleteCompetitionSummary> = {}
): AthleteCompetitionSummary {
  return {
    competition_id: id,
    division: null,
    competition_name: id,
    competition_slug: id,
    competition_date: date,
    category_name: 'Men -80kg',
    rank: 1,
    total: null,
    total_record: null,
    ris_score: null,
    ris_source: null,
    status: 'competed',
    event: 'MPDS',
    lifts: Object.entries(lifts).map(([movement_name, best_weight]) => ({
      movement_name: movement_name as AthleteCompetitionSummary['lifts'][number]['movement_name'],
      best_weight,
      record: null,
      attempts: [],
    })),
    ...overrides,
  };
}

const FULL = { 'Muscle-up': '20', 'Pull-up': '60', Dips: '80', Squat: '140' };

const totals = (competitions: AthleteCompetitionSummary[]) =>
  meetTotals(competitions).map(({ competition, total, lifts }) => [
    competition.competition_id,
    total,
    lifts.map(({ lift, value }) => `${lift.code}${value}`).join(' '),
  ]);

it('keeps one bar per full MPDS meet, oldest first, with each lift in order', () => {
  const competitions = [
    result('later', '2025-06-01', FULL, { total: '300' }),
    result('earlier', '2024-01-01', { ...FULL, Squat: '120' }, { total: '280' }),
  ];

  expect(totals(competitions)).toEqual([
    ['earlier', 280, 'M20 P60 D80 S120'],
    ['later', 300, 'M20 P60 D80 S140'],
  ]);
});

it('leaves out other formats, missing lifts, results without a total and meets not competed', () => {
  const competitions = [
    result('pd', '2025-01-01', { 'Pull-up': '60', Dips: '80' }, { event: 'PD', total: '140' }),
    result('bombed', '2025-02-01', { ...FULL, 'Muscle-up': null }, { total: null }),
    result('no-total', '2025-03-01', FULL, { total: null }),
    result('dq', '2025-04-01', FULL, { total: '300', status: 'disqualified' }),
    result('undated', 'invalid', FULL, { total: '300' }),
    result('kept', '2025-05-01', FULL, { total: '300' }),
  ];

  expect(totals(competitions).map(([id]) => id)).toEqual(['kept']);
});

it('keeps the best total when the athlete entered two contests at one meet', () => {
  const competitions = [
    result('meet', '2025-01-01', FULL, { division: 'Open', total: '300' }),
    result('meet', '2025-01-01', { ...FULL, Squat: '150' }, { division: 'Elite', total: '310' }),
  ];

  expect(totals(competitions)).toEqual([['meet', 310, 'M20 P60 D80 S150']]);
});
