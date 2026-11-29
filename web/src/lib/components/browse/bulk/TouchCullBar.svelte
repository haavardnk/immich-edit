<script lang="ts">
  import BulkCullControls from '#lib/components/browse/bulk/BulkCullControls.svelte';
  import { TAB_BAR_BOTTOM } from '#lib/components/shell/touch/touchChrome.ts';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { CULL_BAR, CULL_LABELS, CULL_STARS } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
</script>

<div
  role="toolbar"
  aria-label="Culling"
  aria-disabled={!bulkScope.allOwned || undefined}
  class="flex shrink-0 items-start justify-center border-t border-hairline bg-light-50 px-2 pt-0.5 pb-(--tab-bar-pad) {CULL_BAR}"
  style:height={TAB_BAR_BOTTOM}
>
  <div class="flex items-center {bulkScope.allOwned ? '' : 'opacity-50'}">
    <BulkCullControls
      size="touch"
      stars={CULL_STARS}
      labels={CULL_LABELS}
      locked={bulkActions.metaBusy || bulkScope.count === 0}
    />
  </div>
</div>
