import { expect, it } from 'vitest';
import { isFullEvent, risProvenance } from './ranking';

const meet = (participants: { ris_score?: string; ris_source?: string }[]) => ({
  categories: [{ participants }],
});

it('reads a meet as recomputed when any score was computed from a bodyweight', () => {
  expect(risProvenance(meet([{ ris_score: '312.45', ris_source: 'computed' }]))).toBe('recomputed');
});

it('reads a meet as reported only when no score in it could be recomputed', () => {
  expect(risProvenance(meet([{ ris_score: '300', ris_source: 'reported' }]))).toBe('reported');
  expect(
    risProvenance(
      meet([
        { ris_score: '300', ris_source: 'reported' },
        { ris_score: '312.45', ris_source: 'computed' },
      ])
    )
  ).toBe('recomputed');
});

it('has no provenance when no athlete has a score', () => {
  expect(risProvenance(meet([{}, {}]))).toBeNull();
});

it('treats only the MPDS event as full', () => {
  expect(isFullEvent('MPDS')).toBe(true);
  for (const partial of ['S', 'PD', 'MPD', null, undefined]) {
    expect(isFullEvent(partial)).toBe(false);
  }
});
