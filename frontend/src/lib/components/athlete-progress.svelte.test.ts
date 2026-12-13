import { expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { render } from 'vitest-browser-svelte';
import AthleteProgress from './athlete-progress.svelte';
import type { AthleteCompetitionSummary } from '#lib/types/athlete.js';
import { meetTotals } from '#lib/utils/athlete-progress.js';
import { WEIGHT_UNIT_CONTEXT, WeightPreference } from '#lib/state/weight-unit.svelte.js';

vi.mock('$app/paths', () => ({
  resolve: (path: string, params?: Record<string, string>) =>
    path.startsWith('/')
      ? path.replace(/\[([^\]]+)\]/g, (_, key) => params?.[key] ?? '')
      : `/${path}`,
}));

const meet = (
  id: string,
  date: string,
  lifts: Record<string, string | null>,
  total: string | null,
  event = 'MPDS'
): AthleteCompetitionSummary => ({
  competition_id: id,
  competition_name: id,
  competition_slug: id,
  competition_date: date,
  category_name: 'Men -80 kg',
  division: null,
  rank: 1,
  total,
  total_record: null,
  ris_score: null,
  ris_source: null,
  status: 'competed',
  event,
  lifts: Object.entries(lifts).map(([movement_name, best_weight]) => ({
    movement_name: movement_name as AthleteCompetitionSummary['lifts'][number]['movement_name'],
    best_weight,
    record: null,
    attempts: [],
  })),
});

const FULL = { 'Muscle-up': '0', 'Pull-up': '40', Dips: '90', Squat: '150' };

const meets = meetTotals([
  meet('First meet', '2024-01-01', FULL, '280'),
  meet('Second meet', '2025-01-01', { ...FULL, 'Pull-up': '45' }, '285'),
  meet('Pull and dip', '2025-03-01', { 'Pull-up': '50', Dips: '95' }, '145', 'PD'),
]);

it('stacks the four lifts of every full MPDS meet, total on top', async () => {
  render(AthleteProgress, { meets });
  const legend = page.getByRole('list');
  await expect.element(legend).toBeVisible();
  expect(
    legend
      .getByRole('listitem')
      .elements()
      .map((item) => item.textContent?.trim())
  ).toEqual(['Muscle Up', 'Pull Up', 'Dips', 'Squat']);
  expect(page.getByRole('button').elements()).toHaveLength(2);
  await expect.element(page.getByText('285', { exact: true })).toBeInTheDocument();
});

it('shows each lift and the total, linked to the meet sorted by total', async () => {
  render(AthleteProgress, { meets, athleteSlug: 'alex-martin' });
  await userEvent.hover(page.getByRole('heading', { name: 'Performance over time' }));
  await expect.element(page.getByRole('tooltip')).not.toBeInTheDocument();
  page
    .getByRole('button', { name: /Second meet.*Total 285 kg/ })
    .element()
    .focus();
  const tooltip = page.getByRole('tooltip');
  await expect.element(tooltip).toBeInTheDocument();
  const text = tooltip.element().textContent?.replace(/\s+/g, ' ');
  expect(text).toContain('Pull Up 45 kg');
  expect(text).toContain('Total 285 kg');
  await expect
    .element(tooltip.getByRole('link', { name: 'Second meet' }))
    .toHaveAttribute('href', '/en/competitions/Second meet?movement=total&athlete=alex-martin');
  await page
    .getByRole('button', { name: /Second meet/ })
    .element()
    .dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  await expect.element(tooltip).not.toBeInTheDocument();
});

it('converts weights to pounds and keeps a real zero', async () => {
  render(AthleteProgress, {
    props: { meets },
    context: new Map([[WEIGHT_UNIT_CONTEXT, new WeightPreference(() => 'lb')]]),
  });
  await expect
    .element(page.getByRole('button', { name: /Second meet.*Total 628.32 lb.*Dips 198.42/ }))
    .toBeInTheDocument();
  await expect
    .element(page.getByRole('button', { name: /First meet.*Muscle Up 0,/ }))
    .toBeInTheDocument();
});

it('hides the chart until two full MPDS meets exist', async () => {
  render(AthleteProgress, { meets: meets.slice(0, 1) });
  await expect
    .element(page.getByRole('heading', { name: 'Performance over time' }))
    .not.toBeInTheDocument();
  expect(page.getByRole('button').elements()).toHaveLength(0);
});
