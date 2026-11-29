import { expect, it } from 'vitest';
import { render } from 'svelte/server';
import AthleteProgress from './athlete-progress.svelte';
import AthleteBalance from './athlete-balance.svelte';
import { MOVEMENTS } from '#lib/types/enums.js';
import { WEIGHT_UNIT_CONTEXT, WeightPreference } from '#lib/state/weight-unit.svelte.js';
import { meetTotals } from '#lib/utils/athlete-progress.js';

const FULL = (squat: string) =>
  MOVEMENTS.map((movement_name) => ({
    movement_name,
    best_weight: movement_name === 'Squat' ? squat : '50',
    record: null,
    attempts: [],
  }));

const meet = (id: string, date: string, squat: string, total: string) => ({
  competition_id: id,
  competition_name: id,
  competition_slug: id,
  competition_date: date,
  category_name: 'Men -80kg',
  division: null,
  rank: 1,
  total,
  total_record: null,
  ris_score: null,
  ris_source: null,
  status: 'competed' as const,
  event: 'MPDS',
  lifts: FULL(squat),
});

it.each(['kg', 'lb'] as const)(
  'renders every stacked bar and %s totals in the initial HTML without client effects',
  (unit) => {
    const { body } = render(AthleteProgress, {
      context: new Map([[WEIGHT_UNIT_CONTEXT, new WeightPreference(() => unit)]]),
      props: {
        meets: meetTotals([
          meet('euros', '2024-11-02', '150', '300'),
          meet('worlds', '2025-06-01', '160', '310'),
        ]),
      },
    });
    expect(body).toContain('aria-label="Performance over time"');
    expect(body).toContain(unit === 'kg' ? 'Total 310 kg' : 'Total 683.43 lb');
    expect(body.match(/<rect[^>]*fill="var\(--color-lift-/g)).toHaveLength(8);
    expect(body).not.toMatch(/(?:x|y|width|height)="[^"]*NaN/);
  }
);

it('renders the balance outline in the initial HTML with finite coordinates', () => {
  const { body } = render(AthleteBalance, {
    props: {
      balance: {
        category: 'Men -80kg',
        total: '400',
        competition_name: 'Euros',
        competition_slug: 'euros',
        competition_date: '2024-11-02',
        field: 12,
        lifts: MOVEMENTS.map((movement_name) => ({
          movement_name,
          value: '100',
          share: 25,
          class_share: 24,
          class_spread: 2,
        })),
      },
    },
  });
  expect(body).toContain('Muscle-up: 25.0% of total, reference 24.0%');
  expect(body).toMatch(/<path d="M[\d.-]+,[\d.-]+/);
  expect(body).not.toMatch(/(?:cx|cy|d)="[^"]*NaN/);
});
