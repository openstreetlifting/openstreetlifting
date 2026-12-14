<script lang="ts">
  import { useI18n } from '#lib/i18n/index.js';
  import { ATHLETE_STATUS_LABEL, athleteStatusTitle } from '#lib/constants/athlete-status.js';
  import { STATUS_FLAG } from '#lib/constants/table.js';
  import type { AthleteStatus } from '#lib/types/enums.js';

  const i18n = useI18n();

  let { status, reason = null }: { status: AthleteStatus; reason?: string | null } = $props();
</script>

{#if status !== 'competed'}
  <span
    class="shrink-0 text-micro font-medium tracking-wide uppercase {STATUS_FLAG}"
    title={athleteStatusTitle(status, reason, i18n.locale)}
  >
    {ATHLETE_STATUS_LABEL[status]}
  </span>
{/if}
