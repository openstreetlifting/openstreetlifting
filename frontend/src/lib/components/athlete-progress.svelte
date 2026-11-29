<script lang="ts">
  import ChartPanel from '#lib/components/ui/chart-panel.svelte';
  import { useI18n } from '#lib/i18n/index.js';
  import { useWeightUnit } from '#lib/state/weight-unit.svelte.js';
  import { CHART, TEXT } from '#lib/constants/typography.js';
  import { AXIS, BAND_AXIS, PLOT_PADDING, yTitle } from '#lib/utils/chart.js';
  import {
    MIN_CHARTED_MEETS,
    competitionFocusQuery,
    type MeetTotal,
  } from '#lib/utils/athlete-progress.js';
  import { LIFTS } from '#lib/constants/lift.js';
  import { formatLongDate } from '#lib/utils/format.js';
  import { resolve } from '$app/paths';
  import { Chart, Tooltip, type ChartState } from 'layerchart';
  import { scaleBand, scaleLinear, type ScaleBand } from 'd3-scale';

  const i18n = useI18n();
  const weights = useWeightUnit();

  let { meets, athleteSlug }: { meets: MeetTotal[]; athleteSlug?: string } = $props();

  const BAR_WIDTH = 40;
  const LABEL_ROOM = 18;
  const MIN_LABEL_WIDTH = 72;
  const STACK_ORDER = [...LIFTS].reverse();

  let chartWidth = $state<number>();
  let measuredHeight = $state<number>();
  const chartHeight = $derived(measuredHeight || 448);
  type BarChart = ChartState<MeetTotal, ScaleBand<string>>;
  let chartContext = $state<BarChart>();

  const charted = $derived(meets.length >= MIN_CHARTED_MEETS);
  const yDomain = $derived.by(() => {
    const high = Math.max(...meets.map((meet) => weights.value(meet.total)));
    return scaleLinear()
      .domain([0, high * 1.08])
      .nice(4)
      .domain();
  });
  const month = $derived(
    new Intl.DateTimeFormat(i18n.locale, { month: 'short', year: 'numeric', timeZone: 'UTC' })
  );
  const year = $derived(new Intl.DateTimeFormat(i18n.locale, { year: 'numeric', timeZone: 'UTC' }));
  const crowded = $derived((chartWidth || 400) / Math.max(meets.length, 1) < MIN_LABEL_WIDTH);
  const labels = $derived(
    new Map(
      meets.map((meet, index) => {
        const id = meet.competition.competition_id;
        if (!crowded) return [id, month.format(meet.timestamp)];
        const label = year.format(meet.timestamp);
        const previous = index > 0 ? year.format(meets[index - 1].timestamp) : null;
        return [id, label === previous ? '' : label];
      })
    )
  );

  function segments(meet: MeetTotal) {
    let base = 0;
    return STACK_ORDER.map((lift) => {
      const value = meet.lifts.find((entry) => entry.lift.key === lift.key)?.value ?? 0;
      const segment = { lift, from: base, to: base + weights.value(value) };
      base = segment.to;
      return segment;
    });
  }

  function competitionLink(meet: MeetTotal) {
    const query = competitionFocusQuery('total', athleteSlug);
    return i18n.href(resolve(`competitions/${meet.competition.competition_slug}?${query}`));
  }

  function barLabel(meet: MeetTotal): string {
    const lifts = meet.lifts
      .map(({ lift, value }) => `${i18n.t(lift.label)} ${weights.format(value, i18n.locale)}`)
      .join(', ');
    return `${meet.competition.competition_name}, ${formatLongDate(meet.competition.competition_date, i18n.locale)}, ${i18n.t('Total')} ${weights.format(meet.total, i18n.locale)} ${weights.unit}: ${lifts}`;
  }

  function hide(context: BarChart) {
    context.tooltip.isHoveringTooltipContent = false;
    context.tooltip.hide();
  }
</script>

<ChartPanel title={i18n.t('Performance over time')}>
  <ul class="{TEXT.meta} mb-2 flex flex-wrap gap-x-4 gap-y-1 text-secondary">
    {#each LIFTS as lift (lift.key)}
      <li class="flex items-center gap-2">
        <span class="size-2.5 rounded-xs" style:background={lift.tone} aria-hidden="true"></span>
        {i18n.t(lift.label)}
      </li>
    {/each}
  </ul>

  {#if charted}
    {#key weights.unit}
      <div
        class="{CHART.plot} w-full"
        bind:clientWidth={chartWidth}
        bind:clientHeight={measuredHeight}
        onfocusout={(event) => {
          if (
            event.relatedTarget instanceof Node &&
            event.currentTarget.contains(event.relatedTarget)
          )
            return;
          if (chartContext) hide(chartContext);
        }}
      >
        <Chart
          bind:context={chartContext}
          ssr
          width={chartWidth || 400}
          height={chartHeight}
          data={meets}
          x={(meet: MeetTotal) => meet.competition.competition_id}
          y={(meet: MeetTotal) => weights.value(meet.total)}
          xScale={scaleBand().paddingInner(0.3).paddingOuter(0.15)}
          yScale={scaleLinear()}
          {yDomain}
          padding={{ ...PLOT_PADDING, right: 12, bottom: 36 }}
          axis
          grid={{ x: false, y: true }}
          rule={false}
          tooltipContext={{ mode: 'manual' }}
          props={{
            svg: {
              viewBox: `0 0 ${chartWidth || 400} ${chartHeight}`,
              preserveAspectRatio: 'none',
            },
            xAxis: {
              ...BAND_AXIS,
              tickLabelProps: { ...BAND_AXIS.tickLabelProps, class: CHART.tick },
              format: (id: string) => labels.get(id) ?? '',
            },
            yAxis: {
              ...AXIS,
              ...yTitle(weights.unit),
              ticks: 4,
              format: (value: number) => i18n.number(value),
            },
          }}
          role="group"
          aria-label={i18n.t('Performance over time')}
          class="relative max-h-full max-w-full"
        >
          {#snippet marks({ context })}
            {@const band = context.xScale.bandwidth?.() ?? 0}
            {@const width = Math.min(band, BAR_WIDTH)}
            {#each meets as meet (meet.competition.competition_id)}
              {@const x =
                (context.xScale(meet.competition.competition_id) ?? 0) + (band - width) / 2}
              {@const top = context.yScale(weights.value(meet.total))}
              {@const active = context.tooltip.data === meet}
              <g opacity={context.tooltip.data && !active ? 0.55 : 1}>
                {#each segments(meet) as segment (segment.lift.key)}
                  <rect
                    {x}
                    y={context.yScale(segment.to)}
                    {width}
                    height={Math.max(0, context.yScale(segment.from) - context.yScale(segment.to))}
                    fill={segment.lift.tone}
                    class="stroke-canvas"
                    stroke-width="1"
                  />
                {/each}
              </g>
              <text
                x={x + width / 2}
                y={top - 6}
                text-anchor="middle"
                class="pointer-events-none fill-secondary font-mono text-micro"
                aria-hidden="true"
              >
                {i18n.number(weights.value(meet.total))}
              </text>
              <rect
                {x}
                y={top - LABEL_ROOM}
                {width}
                height={Math.max(0, context.yScale(0) - top + LABEL_ROOM)}
                fill="transparent"
                class="cursor-pointer outline-none focus-visible:stroke-focus"
                stroke-width="2"
                role="button"
                tabindex="0"
                aria-label={barLabel(meet)}
                aria-pressed={active}
                onpointerenter={(event) => {
                  if (event.pointerType !== 'touch') context.tooltip.show({ data: meet });
                }}
                onpointerleave={(event) => {
                  if (event.pointerType !== 'touch') context.tooltip.hide();
                }}
                onclick={() => context.tooltip.show({ data: meet })}
                onfocus={() => context.tooltip.show({ data: meet })}
                onkeydown={(event) => {
                  if (event.key === 'Escape') hide(context);
                  if (event.key === 'Enter' || event.key === ' ') {
                    event.preventDefault();
                    context.tooltip.show({ data: meet });
                  }
                }}
              />
            {/each}
          {/snippet}
          {#snippet tooltip({ context })}
            <Tooltip.Root
              {context}
              x="data"
              y="data"
              xOffset={(context.xScale.bandwidth?.() ?? 0) / 2}
              yOffset={LABEL_ROOM + 6}
              anchor="bottom"
              contained="container"
              portal={false}
              pointerEvents
              motion="none"
              fadeDuration={0}
              variant="none"
              onkeydown={(event) => {
                if (event.key === 'Escape') hide(context);
              }}
              classes={{ content: CHART.tooltip }}
            >
              {#snippet children({ data: meet })}
                <div role="tooltip" aria-live="polite">
                  <a
                    href={competitionLink(meet)}
                    class="{CHART.tooltipTitle} underline decoration-stroke-strong underline-offset-4"
                  >
                    {meet.competition.competition_name}
                  </a>
                  <dl class={CHART.tooltipRows}>
                    {#each meet.lifts as { lift, value } (lift.key)}
                      <dt class="flex items-center gap-2">
                        <span
                          class="size-2 rounded-xs"
                          style:background={lift.tone}
                          aria-hidden="true"
                        ></span>
                        {i18n.t(lift.label)}
                      </dt>
                      <dd class={CHART.tooltipValue}>
                        {weights.format(value, i18n.locale)}
                        {weights.unit}
                      </dd>
                    {/each}
                    <dt class="font-medium text-ink">{i18n.t('Total')}</dt>
                    <dd class="{CHART.tooltipValue} font-medium">
                      {weights.format(meet.total, i18n.locale)}
                      {weights.unit}
                    </dd>
                  </dl>
                </div>
              {/snippet}
            </Tooltip.Root>
          {/snippet}
        </Chart>
      </div>
    {/key}
  {:else}
    <div
      class="{CHART.plot} flex w-full items-center justify-center rounded-sm border border-dashed border-stroke"
    >
      <p class="{TEXT.meta} text-muted">
        {i18n.t('Shown after two full MPDS meets.')}
      </p>
    </div>
  {/if}
</ChartPanel>
