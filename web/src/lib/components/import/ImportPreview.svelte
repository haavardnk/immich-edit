<script lang="ts">
  import ImportPicture from '#lib/components/import/ImportPicture.svelte';
  import ImportStrip from '#lib/components/import/ImportStrip.svelte';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { cameraLine, shotLabel, type ImportItem } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { Icon, Tooltip } from '@immich/ui';
  import { mdiCheckCircle, mdiCircleOutline } from '@mdi/js';
  import { mergeProps } from 'bits-ui';

  let { scan, item }: { scan: CardScan; item: ImportItem } = $props();

  const checked = $derived(scan.selection.has(item.id));
  const checkLabel = $derived(
    hint(checked ? 'Leave out this photo' : 'Select this photo', 'importCheck')
  );
</script>

<div class="flex h-full min-w-0 flex-col" data-testid="import-preview">
  <ImportPicture {scan} {item} />
  <div class="flex items-center gap-3 border-t border-hairline px-3 py-2">
    <Tooltip text={checkLabel}>
      {#snippet child({ props })}
        <button
          {...mergeProps(props, {
            type: 'button' as const,
            'aria-label': 'Select',
            'aria-pressed': checked,
            onclick: importView.toggle,
            class: `flex size-6 shrink-0 items-center justify-center rounded-full outline-none transition-colors duration-fast focus-visible:ring-2 focus-visible:ring-primary touch:-m-2 touch:size-11 ${checked ? 'text-primary' : 'text-dark/65 hover:text-dark'}`
          })}
        >
          <Icon icon={checked ? mdiCheckCircle : mdiCircleOutline} size="24px" aria-hidden="true" />
        </button>
      {/snippet}
    </Tooltip>
    <div class="min-w-0 flex-1">
      <p class="truncate text-label font-semibold text-light-950">{shotLabel(item)}</p>
      <p class="truncate text-caption text-dark/65">{cameraLine(item)}</p>
    </div>
    <p class="shrink-0 text-caption text-dark/65 tabular-nums">
      {fmtSize(item.size)} · {importView.place}
    </p>
  </div>
  <ImportStrip {scan} />
</div>
