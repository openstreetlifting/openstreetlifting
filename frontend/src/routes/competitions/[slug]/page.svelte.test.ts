import { afterEach, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { page as appPage } from '$app/state';
import { render } from 'vitest-browser-svelte';
import CompetitionPage from './+page.svelte';
import type { PageData } from './$types';
import { I18N_CONTEXT, I18n } from '#lib/i18n/index.js';

vi.mock('$app/env/public', () => ({
  PUBLIC_SITE_URL: 'https://openstreetlifting.org',
  PUBLIC_ENVIRONMENT: '',
}));
vi.mock('$app/paths', () => ({
  resolve: (path: string, params?: Record<string, string>) =>
    path.startsWith('/')
      ? path.replace(/\[([^\]]+)\]/g, (_, key) => params?.[key] ?? '')
      : `/${path}`,
}));
vi.mock('$app/state', () => ({
  page: {
    url: new URL('http://localhost/fr/competitions/current?page=2&gender=M'),
    state: {},
    data: { risEdition: 2026 },
  },
  navigating: {},
}));
vi.mock('$app/navigation', () => ({
  afterNavigate: vi.fn(),
  beforeNavigate: vi.fn(),
  goto: vi.fn(),
}));

function data(status: 'upcoming' | 'completed' = 'upcoming'): PageData {
  return {
    locale: 'fr',
    risEdition: 2026,
    formula: null,
    competition: {
      competition_id: 'meet',
      created_at: '2026-01-01T00:00:00',
      federation_id: 'organizer',
      event_code: null,
      lifter_count: null,
      name: 'Current edition',
      slug: 'current',
      status,
      rank_by: null,
      score_name: null,
      start_date: '2026-11-01',
      end_date: '2026-11-01',
      city: null,
      venue: null,
      region: null,
      country: 'FR',
      federation: {
        federation_id: 'organizer',
        name: 'Organizer',
        abbreviation: null,
        country: 'FR',
      },
      movements: [],
      categories:
        status === 'upcoming'
          ? []
          : [
              {
                category: {
                  name: 'Men -80kg',
                  gender: 'M',
                  weight_class: '-80kg',
                  division: null,
                  rank_by: 'total',
                },
                participants: [],
              },
            ],
      editions: [
        { slug: 'original-2023', name: 'Original name', start_date: '2023-06-15' },
        { slug: 'previous-2025', name: 'Previous edition', start_date: '2025-01-01' },
        { slug: 'current', name: 'Current edition', start_date: '2026-11-01' },
      ],
    },
  };
}

const startUrl = appPage.url;
const visit = (query: string) => {
  appPage.url = new URL(`http://localhost/en/competitions/current${query}`);
};
afterEach(() => {
  appPage.url = startUrl;
});

it.each(['upcoming', 'completed'] as const)(
  'links previous editions on a %s page with compact years and clean URLs',
  async (status) => {
    render(CompetitionPage, {
      props: { data: data(status) },
      context: new Map([[I18N_CONTEXT, new I18n(() => 'fr')]]),
    });
    const nav = page.getByRole('navigation', { name: 'Édition' });
    await expect.element(nav).toBeVisible();
    const links = nav.getByRole('link').elements();
    expect(links.map((link) => link.getAttribute('href'))).toEqual([
      '/fr/competitions/original-2023',
      '/fr/competitions/previous-2025',
    ]);
    await expect.element(nav.getByRole('link').first()).toHaveTextContent('2023');
    await expect
      .element(nav.getByRole('link').first())
      .toHaveAccessibleName('2023 · Original name');
    await expect
      .element(nav.getByRole('link').first())
      .toHaveAttribute('title', 'Original name · 15 juin 2023');
  }
);

it('adds localized short dates when previous editions share a year', async () => {
  const repeated = data();
  repeated.competition.editions = [
    { slug: 'original', name: 'Original edition', start_date: '2023-06-15' },
    { slug: 'spring', name: 'Revolutions', start_date: '2025-03-29' },
    { slug: 'autumn', name: 'Resurrections', start_date: '2025-10-18' },
    { slug: 'current', name: 'Current edition', start_date: '2026-11-01' },
  ];
  render(CompetitionPage, {
    props: { data: repeated },
    context: new Map([[I18N_CONTEXT, new I18n(() => 'fr')]]),
  });
  const links = page.getByRole('navigation', { name: 'Édition' }).getByRole('link');
  expect(links.elements().map((link) => link.textContent?.trim())).toEqual([
    '2023',
    '2025 · 29 mars',
    '2025 · 18 oct.',
  ]);
});

it('distinguishes a previous edition in the current year and updates after navigation', async () => {
  const current = data();
  current.competition.start_date = '2025-10-18';
  current.competition.end_date = '2025-10-18';
  current.competition.editions[2].start_date = '2025-10-18';
  const screen = await render(CompetitionPage, { data: current });
  const links = page.getByRole('navigation', { name: 'Edition' }).getByRole('link');
  await expect.element(links.last()).toHaveTextContent('2025 · 1 Jan');
  const earlier = data();
  earlier.competition.start_date = '2025-01-01';
  earlier.competition.end_date = '2025-01-01';
  earlier.competition.editions = [
    { slug: 'original-2023', name: 'Original name', start_date: '2023-06-15' },
    { slug: 'current', name: 'Current edition', start_date: '2025-01-01' },
  ];
  await screen.rerender({ data: earlier });
  expect(links.elements()).toHaveLength(1);
  await expect.element(links.first()).toHaveTextContent('2023');
  await expect.element(links.first()).toHaveAttribute('href', '/en/competitions/original-2023');
});

it('links later editions and marks the current edition without a link', async () => {
  const earlier = data('completed');
  earlier.competition.slug = 'previous-2025';
  earlier.competition.name = 'Previous edition';
  earlier.competition.start_date = '2025-01-01';
  earlier.competition.end_date = '2025-01-01';
  render(CompetitionPage, { data: earlier });
  const nav = page.getByRole('navigation', { name: 'Edition' });
  const next = nav.getByRole('link', { name: '2026 · Current edition' });
  await expect.element(next).toHaveAttribute('href', '/en/competitions/current');
  expect(nav.element().querySelector('[aria-current="page"]')?.textContent?.trim()).toBe('2025');
  expect(nav.getByRole('link').elements()).toHaveLength(2);
});

it.each([false, true])(
  'omits the section with no other editions (assigned: %s)',
  async (assigned) => {
    const first = data();
    first.competition.editions = assigned
      ? [{ slug: 'current', name: 'Current edition', start_date: '2026-11-01' }]
      : [];
    render(CompetitionPage, { data: first });
    expect(page.getByRole('navigation', { name: 'Edition' }).elements()).toHaveLength(0);
    await expect
      .element(page.getByRole('heading', { name: /Current edition/, level: 1 }))
      .toBeVisible();
  }
);

it.each([
  ['DCSV', true, '79.3'],
  ['MACHBAR', true, null],
  ['Organizer', false, '79.3'],
])(
  'shows age for %s results: %s, and the weight column only when a bodyweight is known',
  async (federation, shown, bodyweight) => {
    const results = data('completed');
    results.competition.federation.name = federation;
    results.competition.categories[0].participants = [
      {
        participant_id: 'entry',
        athlete: {
          athlete_id: 'athlete',
          first_name: 'Ada',
          last_name: 'Lovelace',
          gender: 'M',
          country: 'DE',
          slug: 'ada-lovelace',
        },
        age: 27,
        bodyweight,
        rank: null,
        ris_score: null,
        ris_source: null,
        reported_score: null,
        status: 'competed',
        status_reason: null,
        lifts: [],
        total: null,
        total_record: null,
      },
    ];
    render(CompetitionPage, { data: results });
    await expect.element(page.getByRole('link', { name: 'Ada Lovelace' })).toBeVisible();
    const text = (selector: string) =>
      [...document.querySelectorAll(selector)].map((element) =>
        element.textContent?.replace(/\s+/g, ' ').trim()
      );
    expect(text('th').includes('Age')).toBe(shown);
    expect(text('th').includes('Weight kg')).toBe(bodyweight !== null);
    expect(text('td').includes('27')).toBe(shown);
    expect(text('td').includes('79.3')).toBe(bodyweight !== null);
  }
);

it('switches between division boards and lists how each division is ranked', async () => {
  const results = data('completed');
  results.competition.categories = [
    {
      category: {
        name: 'Open Men -80kg',
        gender: 'M',
        weight_class: '-80kg',
        division: 'Open',
        rank_by: 'total',
      },
      participants: [lifter('Open')],
    },
    {
      category: {
        name: 'FNSL Elite Mixed',
        gender: 'MX',
        weight_class: '',
        division: 'FNSL Elite',
        rank_by: 'ris',
      },
      participants: [],
    },
  ];
  visit('?division=FNSL+Elite');
  results.formula = { year: 2026, is_current: true } as PageData['formula'];
  render(CompetitionPage, { data: results });

  const tabs = page.getByRole('navigation', { name: 'Divisions' });
  await expect.element(tabs).toBeVisible();
  await expect
    .element(tabs.getByRole('link', { name: 'Open' }))
    .toHaveAttribute('href', '/en/competitions/current');
  await expect.element(tabs.getByText('FNSL Elite')).toHaveAttribute('aria-current', 'page');
  const pairs = () =>
    [...document.querySelectorAll('dl')].map((list) =>
      [...list.querySelectorAll(':scope > dt')].map((term) => [
        term.textContent?.trim(),
        term.nextElementSibling?.textContent?.replace(/\s+/g, ' ').trim(),
      ])
    );
  await expect.element(page.getByText('Ranked by RIS', { exact: true })).toBeVisible();
  expect(pairs()).toContainEqual([
    ['Format', expect.any(String)],
    ['Divisions', 'Open, FNSL Elite'],
  ]);
  expect(pairs()).toContainEqual([['Men and women', 'Ranked by RIS']]);
  const terms = pairs()
    .flat()
    .map(([term]) => term);
  expect(terms).not.toContain('Division');
  expect(terms).not.toContain('Ranked by');
});

const fieldRows = () =>
  [...document.querySelectorAll('dt')]
    .map((term) => [
      term.textContent?.trim(),
      term.nextElementSibling?.textContent?.replace(/\s+/g, ' ').trim(),
    ])
    .filter(([term]) => ['Women', 'Men', 'Men and women'].includes(term ?? ''));

const field = (gender: 'M' | 'F' | 'MX', weight_class: string, rank_by: 'total' | 'ris') => ({
  category: { name: '', gender, weight_class, division: null, rank_by },
  participants: [],
});

it('states each field on one line with its rule and weight classes', async () => {
  render(CompetitionPage, { data: data('completed') });

  await expect.element(page.getByRole('list', { name: "Men's weight classes" })).toBeVisible();
  const terms = [...document.querySelectorAll('dt')].map((term) => term.textContent?.trim());
  expect(terms).not.toContain('Ranked by');
  expect(terms).not.toContain('Division');
  expect(fieldRows()).toEqual([
    ['Men', expect.stringMatching(/^Ranked by total, by weight class: .80kg$/)],
  ]);
});

it('lists women first and names only the rule for open fields ranked by RIS', async () => {
  const results = data('completed');
  results.competition.categories = [field('M', '', 'ris'), field('F', '', 'ris')];
  render(CompetitionPage, { data: results });

  await expect.element(page.getByRole('banner').getByText('Women', { exact: true })).toBeVisible();
  expect(fieldRows()).toEqual([
    ['Women', 'Ranked by RIS'],
    ['Men', 'Ranked by RIS'],
  ]);
});

it('says open weight when an open field is ranked by total', async () => {
  const results = data('completed');
  results.competition.categories = [field('F', '', 'total')];
  render(CompetitionPage, { data: results });

  await expect.element(page.getByText('Ranked by total, open weight')).toBeVisible();
  expect(fieldRows()).toEqual([['Women', 'Ranked by total, open weight']]);
});

type Entry = PageData['competition']['categories'][number]['participants'][number];
const lifter = (name: string, overrides: Partial<Entry> = {}): Entry => ({
  participant_id: name,
  athlete: {
    athlete_id: name,
    first_name: name,
    last_name: 'Lifter',
    gender: 'M',
    country: 'FR',
    slug: name.toLowerCase(),
  },
  age: null,
  bodyweight: null,
  rank: null,
  ris_score: null,
  ris_source: null,
  reported_score: null,
  status: 'competed',
  status_reason: null,
  lifts: [],
  total: null,
  total_record: null,
  ...overrides,
});

function meet() {
  const results = data('completed');
  results.competition.event_code = 'MPDS';
  results.competition.categories = [
    {
      category: {
        name: 'Men -80kg',
        gender: 'M',
        weight_class: '-80kg',
        division: null,
        rank_by: 'total',
      },
      participants: [
        lifter('Bombed', { status: 'disqualified' }),
        lifter('Second', { rank: 2, total: '250', ris_score: '90', ris_source: 'computed' }),
        lifter('First', { rank: 1, total: '260', ris_score: '85', ris_source: 'computed' }),
      ],
    },
    {
      category: {
        name: 'Women -63kg',
        gender: 'F',
        weight_class: '-63kg',
        division: null,
        rank_by: 'total',
      },
      participants: [
        lifter('Heavy', {
          rank: 1,
          total: '150',
          ris_score: '95',
          ris_source: 'computed',
          athlete: { ...lifter('Heavy').athlete, gender: 'F' },
        }),
      ],
    },
    {
      category: {
        name: 'Women -57kg',
        gender: 'F',
        weight_class: '-57kg',
        division: null,
        rank_by: 'total',
      },
      participants: [
        lifter('Light', {
          rank: 1,
          total: '140',
          athlete: { ...lifter('Light').athlete, gender: 'F' },
        }),
      ],
    },
  ];
  return results;
}

const tableRows = () =>
  [...document.querySelectorAll('tbody tr')].map((row) =>
    [...row.querySelectorAll('td')]
      .slice(0, 2)
      .map((cell) => cell.textContent?.replace(/\s+/g, ' ').trim())
  );

it('opens on one table per contest, women light to heavy, ranked by the meet rule', async () => {
  render(CompetitionPage, { data: meet() });

  await expect.element(page.getByRole('heading', { name: 'Women -57kg' })).toBeVisible();
  const headings = [...document.querySelectorAll('h3')].map((h) =>
    h.textContent?.replace(/\s+/g, ' ').trim()
  );
  expect(headings).toEqual(['Women -57kg', 'Women -63kg', 'Men -80kg']);
  expect(tableRows().slice(2)).toEqual([
    ['1', 'First Lifter'],
    ['2', 'Second Lifter'],
    ['-', 'Bombed Lifter DQ'],
  ]);
  expect([...document.querySelectorAll('th')].map((th) => th.textContent?.trim())).not.toContain(
    'Sex'
  );
});

it('opens a RIS-ranked meet on the official places of each contest', async () => {
  const results = meet();
  results.competition.rank_by = 'ris';
  for (const { category } of results.competition.categories) category.rank_by = 'ris';
  render(CompetitionPage, { data: results });

  await expect.element(page.getByRole('heading', { name: 'Women -57kg' })).toBeVisible();
  expect(document.querySelectorAll('table').length).toBeGreaterThan(1);
  await expect.element(page.getByRole('combobox', { name: 'Sort by' })).toHaveValue('place');
});

it("shows the organiser's score next to the places in a meet ranked by score", async () => {
  const results = meet();
  results.competition.rank_by = 'score';
  results.competition.score_name = 'AESL All4 points';
  for (const { category, participants } of results.competition.categories) {
    category.rank_by = 'score';
    for (const participant of participants) participant.reported_score = '91.25';
  }
  render(CompetitionPage, { data: results });

  await expect.element(page.getByRole('cell', { name: 'AESL All4 points' }).first()).toBeVisible();
  await expect.element(page.getByRole('cell', { name: '91.25' }).first()).toBeVisible();
  expect(fieldRows()).toEqual([
    ['Women', 'Ranked by AESL All4 points, by weight class: -57kg-63kg'],
    ['Men', 'Ranked by AESL All4 points, by weight class: -80kg'],
  ]);
});

it('ranks every lifter on one board with their sex when sorted by RIS', async () => {
  visit('?movement=ris');
  render(CompetitionPage, { data: meet() });

  await expect.element(page.getByRole('cell', { name: 'Sex', exact: true })).toBeVisible();
  await expect.element(page.getByRole('cell', { name: 'Place', exact: true })).toBeVisible();
  expect(document.querySelectorAll('table')).toHaveLength(1);
  expect(tableRows()).toEqual([
    ['1', 'Heavy Lifter'],
    ['2', 'Second Lifter'],
    ['3', 'First Lifter'],
    ['-', 'Light Lifter'],
    ['-', 'Bombed Lifter DQ'],
  ]);
});

it('hides the contests a search leaves empty', async () => {
  visit('?q=first');
  render(CompetitionPage, { data: meet() });

  await expect.element(page.getByRole('heading', { name: 'Men -80kg' })).toBeVisible();
  expect(document.querySelectorAll('h3')).toHaveLength(1);
  expect(tableRows()).toEqual([['1', 'First Lifter']]);
});

it('keeps the sort and search when switching edition, but not the page or athlete', async () => {
  visit('?movement=squat&q=first&page=2&athlete=first');
  render(CompetitionPage, { data: meet() });

  const nav = page.getByRole('navigation', { name: 'Edition' });
  await expect
    .element(nav.getByRole('link').first())
    .toHaveAttribute('href', '/en/competitions/original-2023?movement=squat&q=first');
});
