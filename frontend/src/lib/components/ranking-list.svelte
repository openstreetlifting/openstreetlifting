<script lang="ts">
  import RecordMark from '#lib/components/ui/record-mark.svelte';
  import { liftTone } from '#lib/constants/lift.js';
  import { useI18n } from '#lib/i18n/index.js';
  import { useWeightUnit } from '#lib/state/weight-unit.svelte.js';
  import { slugify } from '#lib/utils/slug.js';
  import type { TablePagination } from '#lib/types/pagination.js';
  import type { RankingEntry } from '#lib/types/ranking.js';
  import {
    Flag,
    Table,
    RisHeader,
    RisScore,
    TABLE_CELL,
    TABLE_HEAD_CELL,
    FROZEN_CELL,
    FROZEN_HEAD_CELL,
    FROZEN_RANK,
    FROZEN_ATHLETE,
    ATHLETE_COLUMN,
    ATHLETE_CONTENT,
    RankHeader,
  } from '#lib/components/ui/index.js';
  import { resolve } from '$app/paths';
  import { formatAthleteName, formatDate } from '#lib/utils/index.js';
  import { CELL, FIGURE, NO_VALUE, SORTED_COLUMN, TEXT_CELL } from '#lib/constants/table.js';
  import { recordFor } from '#lib/utils/records.js';
  import { RANKING_LIFTS, isFullEvent } from '#lib/constants/ranking.js';

  const i18n = useI18n();
  const weights = useWeightUnit();

  interface Props {
    entries: RankingEntry[];
    showFederation?: boolean;
    busy?: boolean;
    pagination: TablePagination;
  }

  let { entries, showFederation = true, busy = false, pagination }: Props = $props();
  const classed = $derived(entries.some((entry) => Boolean(entry.category)));
</script>

<Table
  rows={entries}
  itemName="athlete"
  pageParam="page"
  frozenColumns="athlete"
  {pagination}
  {busy}
>
  {#snippet head()}
    <th class="{TABLE_HEAD_CELL} {FROZEN_HEAD_CELL} {FROZEN_RANK} text-secondary">
      <RankHeader />
    </th>
    <th
      class="{TABLE_HEAD_CELL} {FROZEN_HEAD_CELL} {FROZEN_ATHLETE} {ATHLETE_COLUMN} text-secondary"
    >
      {i18n.t('Athlete')}
    </th>
    <th class="{TABLE_HEAD_CELL} text-secondary">{i18n.t('Total')} ({weights.unit})</th>
    <th class="{TABLE_HEAD_CELL} text-secondary {SORTED_COLUMN}">
      <RisHeader />
    </th>
    {#each RANKING_LIFTS as lift (lift.value)}
      <th class="{TABLE_HEAD_CELL} text-secondary">
        {i18n.movement(lift.label)}
      </th>
    {/each}
    <th class="{TABLE_HEAD_CELL} text-secondary">{i18n.t('Competition')}</th>
    {#if showFederation}
      <th class="{TABLE_HEAD_CELL} text-secondary">{i18n.t('Federation')}</th>
    {/if}
    <th class="{TABLE_HEAD_CELL} text-secondary">{i18n.t('Date')}</th>
    <th class="{TABLE_HEAD_CELL} text-secondary">{i18n.t('Sex')}</th>
    {#if classed}<th class="{TABLE_HEAD_CELL} text-secondary">{i18n.t('Class')}</th>{/if}
  {/snippet}

  {#snippet body(rows)}
    {#each rows as entry (entry.rank + entry.athlete.athlete_id)}
      <tr class="transition-colors">
        <td class="{TABLE_CELL} {FROZEN_CELL} {FROZEN_RANK} {CELL.identity}">
          {entry.rank}
        </td>
        <td class="{TABLE_CELL} {FROZEN_CELL} {FROZEN_ATHLETE} {ATHLETE_COLUMN} {CELL.identity}">
          <span class="flex min-w-0 items-center gap-2 {ATHLETE_CONTENT}">
            <Flag
              link
              countryCode={entry.athlete.country}
              class="shrink-0 [--flag-height:1.25em]"
            />
            <a
              href={i18n.href(resolve(`athletes/${entry.athlete.slug}`))}
              class="truncate underline hover:text-secondary"
            >
              {formatAthleteName(entry.athlete)}
            </a>
          </span>
        </td>
        <td class="{TABLE_CELL} {CELL.counted} {FIGURE}">
          {#if isFullEvent(entry.event)}
            {weights.format(entry.total, i18n.locale)}<RecordMark
              worldOnly
              mark={entry.total_record}
            />
          {:else}{NO_VALUE}{/if}
        </td>
        <td class="{TABLE_CELL} {CELL.counted} {FIGURE}">
          {#if isFullEvent(entry.event)}
            <RisScore value={entry.ris} source={entry.ris_source} />
          {:else}{NO_VALUE}{/if}
        </td>
        <td class="{TABLE_CELL} {CELL.counted} {FIGURE}">
          <span style:color={liftTone('muscleup')}>
            {weights.format(entry.muscleup, i18n.locale)}
          </span><RecordMark worldOnly mark={recordFor(entry.records, 'Muscle-up')} />
        </td>
        <td class="{TABLE_CELL} {CELL.counted} {FIGURE}">
          <span style:color={liftTone('pullup')}>
            {weights.format(entry.pullup, i18n.locale)}
          </span><RecordMark worldOnly mark={recordFor(entry.records, 'Pull-up')} />
        </td>
        <td class="{TABLE_CELL} {CELL.counted} {FIGURE}">
          <span style:color={liftTone('dips')}>
            {weights.format(entry.dips, i18n.locale)}
          </span><RecordMark worldOnly mark={recordFor(entry.records, 'Dips')} />
        </td>
        <td class="{TABLE_CELL} {CELL.counted} {FIGURE}">
          <span style:color={liftTone('squat')}>
            {weights.format(entry.squat, i18n.locale)}
          </span><RecordMark worldOnly mark={recordFor(entry.records, 'Squat')} />
        </td>
        <td class="{TABLE_CELL} {CELL.data}">
          <a
            href={i18n.href(resolve(`competitions/${entry.competition.slug}`))}
            class="{TEXT_CELL.resultCompetition} underline hover:text-secondary"
          >
            {entry.competition.name}
          </a>{#if entry.event && !isFullEvent(entry.event)}
            <span
              class="ml-1 text-secondary"
              title={i18n.t('Format: {event}', { event: entry.event })}
            >
              {entry.event}
            </span>{/if}
        </td>
        {#if showFederation}
          <td class="{TABLE_CELL} {CELL.data}" title={entry.federation.name}>
            <a
              href={i18n.href(
                resolve('/federations/[slug]', { slug: slugify(entry.federation.name) })
              )}
              class="{TEXT_CELL.federation} underline hover:text-ink"
            >
              {entry.federation.abbreviation || entry.federation.name}
            </a>
          </td>
        {/if}
        <td class="{TABLE_CELL} {CELL.data} whitespace-nowrap">
          {formatDate(entry.competition.date, i18n.locale)}
        </td>
        <td class="{TABLE_CELL} {CELL.data}">{entry.athlete.gender}</td>
        {#if classed}<td class="{TABLE_CELL} {CELL.data}">
            {weights.category(entry.category, i18n.locale)}
          </td>{/if}
      </tr>
    {/each}
  {/snippet}
</Table>
