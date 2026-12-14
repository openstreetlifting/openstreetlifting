import { expect, it } from 'vitest';
import { page } from 'vitest/browser';
import { render } from 'vitest-browser-svelte';
import AthleteStatusFlag from './athlete-status-flag.svelte';

it('draws nothing for a result that stands', async () => {
  render(AthleteStatusFlag, { status: 'competed' });
  expect(page.getByText(/^(DQ|NS)$/).elements()).toHaveLength(0);
});

it('labels a disqualification with its reason', async () => {
  render(AthleteStatusFlag, { status: 'disqualified', reason: 'Bombed the muscle-up' });
  await expect
    .element(page.getByText('DQ', { exact: true }))
    .toHaveAttribute('title', 'Disqualified: bombed the muscle-up');
});

it('labels a no-show', async () => {
  render(AthleteStatusFlag, { status: 'no_show' });
  await expect
    .element(page.getByText('NS', { exact: true }))
    .toHaveAttribute('title', 'Did not lift');
});
