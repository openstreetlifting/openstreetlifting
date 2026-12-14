import { expect, it, vi } from 'vitest';
import { render } from 'svelte/server';
import RankingList from './ranking-list.svelte';
import type { RankingEntry } from '#lib/types/ranking.js';

vi.mock('$app/state', () => ({
  page: { url: new URL('https://openstreetlifting.org/federations/fnsl'), data: {} },
}));

vi.mock('$app/paths', () => ({
  resolve: (path: string, params?: Record<string, string>) =>
    path.startsWith('/')
      ? path.replace(/\[([^\]]+)\]/g, (_, key) => params?.[key] ?? '')
      : `/${path}`,
}));

const entry = (event: string | null, total: number, squat: number): RankingEntry => ({
  participant_id: `p-${event}`,
  rank: 1,
  athlete: {
    athlete_id: `a-${event}`,
    first_name: 'Etienne',
    last_name: 'Sahel',
    slug: `etienne-sahel-${event}`,
    country: 'FR',
    gender: 'M',
    bodyweight: 72.1,
    instagram_handle: null,
  },
  category: '-73kg',
  division: null,
  ris: 93.77,
  ris_source: 'reported',
  total,
  total_record: null,
  muscleup: null,
  pullup: null,
  dips: null,
  squat,
  event,
  competition: {
    competition_id: `c-${event}`,
    name: `Meet ${event}`,
    slug: `meet-${event}`,
    date: '2025-12-14',
  },
  federation: { name: 'FNSL', abbreviation: 'FNSL' },
  records: [],
});

const renderRow = (row: RankingEntry) =>
  render(RankingList, {
    props: { entries: [row], pagination: { page: 1, total_items: 1, total_pages: 1 } },
  }).body;

it('blanks the total and RIS of a partial-event row and tags its event', () => {
  const html = renderRow(entry('S', 220, 220));
  expect(html).not.toContain('93.77');
  expect(html.match(/>220</g)).toHaveLength(1);
  expect(html).toContain('title="Format: S"');
});

it('keeps the total and RIS of a full MPDS row without an event tag', () => {
  const html = renderRow(entry('MPDS', 410, 210));
  expect(html).toContain('410');
  expect(html).toContain('93.77');
  expect(html).not.toContain('title="Format:');
});
