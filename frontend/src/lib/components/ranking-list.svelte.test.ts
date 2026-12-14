import { expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { render } from 'vitest-browser-svelte';
import RankingList from './ranking-list.svelte';
import type { RankingEntry } from '#lib/types/ranking.js';

vi.mock('$app/paths', () => ({ resolve: (path: string) => path }));

const entry = (
  rank: number,
  lastName: string,
  status: RankingEntry['status'],
  reason: string | null
): RankingEntry => ({
  participant_id: lastName,
  rank,
  athlete: {
    athlete_id: lastName,
    first_name: 'Camille',
    last_name: lastName,
    slug: lastName.toLowerCase(),
    country: 'FR',
    gender: 'F',
    bodyweight: 62,
    instagram_handle: null,
  },
  category: '-63kg',
  status,
  status_reason: reason,
  division: null,
  ris: null,
  ris_source: null,
  total: null,
  total_record: null,
  muscleup: null,
  pullup: null,
  dips: 62.5,
  squat: null,
  event: 'MPDS',
  competition: {
    competition_id: 'euros',
    name: 'Euros',
    slug: 'euros-2026',
    date: '2026-10-02',
  },
  federation: { name: 'FinalRep', abbreviation: null },
  records: [],
});

it('flags disqualified results only', async () => {
  render(RankingList, {
    entries: [
      entry(1, 'Thrown', 'disqualified', 'Bombed the muscle-up'),
      entry(2, 'Clean', 'competed', null),
    ],
    pagination: { page: 1, total_items: 2, total_pages: 1 },
  });

  const flag = page.getByText('DQ', { exact: true });
  await expect.element(flag).toHaveAttribute('title', 'Disqualified: bombed the muscle-up');
  expect(flag.elements()).toHaveLength(1);
});

it('links flags to the country filter and marks the focused athlete', async () => {
  render(RankingList, {
    entries: [entry(1, 'Thrown', 'disqualified', null), entry(2, 'Clean', 'competed', null)],
    pagination: { page: 1, total_items: 2, total_pages: 1 },
    countryHref: (code: string) => `/custom-filter?country=${code}`,
    focused: 'clean',
  });

  const focused = page.getByRole('row').filter({ hasText: 'Camille Clean' });
  await expect.element(focused).toHaveAttribute('data-focused', '');
  expect(page.getByRole('row').filter({ hasText: 'Camille Thrown' }).element()).not.toHaveAttribute(
    'data-focused'
  );
  expect(focused.element().querySelector('a')?.getAttribute('href')).toContain(
    '/custom-filter?country=FR'
  );
});
