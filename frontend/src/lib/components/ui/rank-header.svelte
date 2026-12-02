<script lang="ts">
  import { useI18n } from '#lib/i18n/index.js';

  let { label = 'Rank' }: { label?: 'Rank' | 'Place' } = $props();

  const i18n = useI18n();
</script>

<span title={i18n.t(label)}>
  <span aria-hidden="true">#</span><span class="sr-only">{i18n.t(label)}</span>
</span>
