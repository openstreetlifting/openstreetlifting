<script lang="ts">
  import { LAYOUT } from '#lib/constants/layout.js';
  import { useI18n } from '#lib/i18n/index.js';
  import { useWeightUnit } from '#lib/state/weight-unit.svelte.js';
  import type { PageData } from './$types';
  import { ResultState, SelectField, FilterBar, RankingsEmpty } from '#lib/components/ui/index.js';
  import RankingList from '#lib/components/ranking-list.svelte';
  import Seo from '#lib/components/seo.svelte';
  import AthletesWithoutMpds from '#lib/components/athletes-without-mpds.svelte';
  import { resolve } from '$app/paths';
  import { page, navigating } from '$app/state';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import { afterNavigate, refreshAll } from '$app/navigation';
  import { byLabel, countryName } from '#lib/utils/index.js';
  import { RANKING_SORTS, RANKING_GENDERS } from '#lib/constants/ranking.js';
  import { RankingsTable } from '#lib/state/rankings-table.svelte.js';
  import { RANKING_FILTERS } from '#lib/constants/filters.js';
  import { rememberRankings } from '#lib/state/rankings-return.svelte.js';
  import { slowNavigation } from '#lib/state/slow-navigation.svelte.js';
  import { listingSeo, websiteLd, SITE_NAME, SITE_DESCRIPTION } from '#lib/seo/index.js';

  const i18n = useI18n();
  const weights = useWeightUnit();

  let { data }: { data: PageData } = $props();

  const countries = $derived(
    byLabel(data.countries, (code) => countryName(code, i18n.locale), i18n.locale)
  );
  const federations = $derived(byLabel(data.federations, (name) => name, i18n.locale));
  const series = $derived(
    byLabel(data.series, (option) => `${option.federation} · ${option.name}`, i18n.locale)
  );

  const table = new RankingsTable({
    basePath: '/',
    filters: RANKING_FILTERS,
    initialUrl: page.url,
  });

  const rankings = $derived(data.initialRankings);
  const pagination = $derived(data.pagination);
  const loading = slowNavigation(() => navigating.to?.url.pathname === page.url.pathname);
  const busy = $derived(loading.current);

  const sorts = RANKING_SORTS;
  const genders = RANKING_GENDERS;

  const seo = $derived(listingSeo(page.url));

  const focused = $derived(page.url.searchParams.get('athlete'));

  function countryFilterHref(code: string): string {
    const params = new SvelteURLSearchParams(page.url.search);
    params.set('country', code.toUpperCase());
    params.delete('page');
    params.delete('athlete');
    return `/?${params}`;
  }

  afterNavigate(({ type, shallow }) => {
    if (shallow) return;

    table.syncFromUrl(page.url, type);
    rememberRankings(page.url.search);
    if (!focused) return;
    requestAnimationFrame(() => {
      document.querySelector('[data-focused]')?.scrollIntoView({ block: 'center' });
    });
  });

  const staleSeries = $derived(
    data.series.some((option) => option.series === table.filters.values.series)
      ? null
      : table.filters.values.series
  );
</script>

<Seo
  title={SITE_NAME}
  description={SITE_DESCRIPTION}
  canonical={seo.canonical}
  noindex={seo.noindex}
  jsonLd={[websiteLd()]}
/>

<div class={LAYOUT.rankings}>
  <h1 class="sr-only">{i18n.t('Streetlifting rankings')}</h1>

  <section
    class="min-w-0 rounded-panel border border-stroke-strong"
    aria-label={i18n.t('Streetlifting rankings')}
  >
    <FilterBar
      embedded
      wideColumns={9}
      bind:search={table.searchFilter}
      placeholder={i18n.t('Search an athlete')}
      onSearch={() => table.handleFilterChange()}
      activeCount={table.filters.activeCount}
      onClear={() => table.clearFilters()}
      clearable={table.narrowed}
    >
      {#snippet primary()}
        <SelectField
          label={i18n.t('Sort by')}
          bind:value={table.movementFilter}
          onchange={() => table.handleFilterChange()}
        >
          {#each sorts as sort (sort.value)}
            <option value={sort.value}>
              {i18n.t('By {sort}', { sort: i18n.t(sort.label) })}
            </option>
          {/each}
        </SelectField>
        <SelectField
          label={i18n.t('Sex')}
          bind:value={table.filters.values.gender}
          onchange={() => {
            table.filters.values.category = null;
            table.handleFilterChange();
          }}
        >
          {#each genders as gender (gender.label)}
            <option value={gender.value}>{i18n.t(gender.label)}</option>
          {/each}
        </SelectField>
      {/snippet}

      <SelectField
        label={i18n.t('Country')}
        bind:value={table.filters.values.country}
        onchange={() => table.handleFilterChange()}
      >
        <option value={null}>{i18n.t('All Countries')}</option>
        {#each countries as countryOption (countryOption)}
          <option value={countryOption}>{countryName(countryOption, i18n.locale)}</option>
        {/each}
      </SelectField>
      <SelectField
        label={i18n.t('Federation')}
        bind:value={table.filters.values.federation}
        onchange={() => table.handleFilterChange()}
      >
        <option value={null}>{i18n.t('All Federations')}</option>
        {#each federations as federationOption (federationOption)}
          <option value={federationOption}>{federationOption}</option>
        {/each}
      </SelectField>
      <SelectField
        label={i18n.t('Series')}
        bind:value={table.filters.values.series}
        onchange={() => table.handleFilterChange()}
      >
        <option value={null}>{i18n.t('All Series')}</option>
        {#each series as seriesOption (seriesOption.series)}
          <option value={seriesOption.series}>
            {seriesOption.federation} · {seriesOption.name}
          </option>
        {/each}
        {#if staleSeries}<option value={staleSeries}>{staleSeries}</option>{/if}
      </SelectField>
      <SelectField
        label={i18n.t('Year')}
        bind:value={table.filters.values.year}
        onchange={() => table.handleFilterChange()}
      >
        <option value={null}>{i18n.t('All Years')}</option>
        {#each data.years as yearOption (yearOption)}
          <option value={yearOption}>{yearOption}</option>
        {/each}
      </SelectField>
      <SelectField
        label={i18n.t('Class')}
        bind:value={table.filters.values.category}
        onchange={() => table.handleFilterChange()}
      >
        <option value={null}>{i18n.t('All Classes')}</option>
        {#each data.classes as classOption (classOption)}
          <option value={classOption}>{weights.category(classOption, i18n.locale)}</option>
        {/each}
      </SelectField>
    </FilterBar>

    {#if data.error}
      <ResultState
        embedded
        kind="error"
        title={i18n.t('Couldn’t load rankings')}
        retry={refreshAll}
      />
    {:else if rankings.length === 0 && !busy}
      {#if !data.otherAthletes}<RankingsEmpty
          embedded
          canReset={table.narrowed || pagination.page > 1}
          resetHref={i18n.href(resolve(''))}
        />{/if}
    {:else}
      <RankingList
        embedded
        entries={rankings}
        {busy}
        sorted={table.movementFilter}
        countryHref={countryFilterHref}
        {focused}
        pagination={{
          ...pagination,
          pageHref: (target) => table.pageHref(target),
          replaceState: true,
        }}
      />
    {/if}
  </section>

  {#if data.otherAthletes && !busy}
    <AthletesWithoutMpds hits={data.otherAthletes.hits} total={data.otherAthletes.total} />
  {/if}
</div>
