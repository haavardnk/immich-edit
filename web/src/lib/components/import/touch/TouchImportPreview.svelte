<script lang="ts">
  import ImportPicture from '#lib/components/import/ImportPicture.svelte';
  import ImportStrip from '#lib/components/import/ImportStrip.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { cameraText, takenText, type ImportItem } from '#lib/import/shots.ts';
  import { fmtSize } from '#lib/utils/exif.ts';

  let { scan, item }: { scan: CardScan; item: ImportItem } = $props();
</script>

<div class="flex h-full min-w-0 flex-col" data-testid="import-preview">
  <ImportPicture {scan} {item} />
  {#if !layout.low}
    <div class="border-t border-hairline bg-light-50 px-4 py-2.5 text-xs text-dark/65">
      <p class="text-label font-semibold text-light-950">{takenText(item)}</p>
      <p class="truncate">{cameraText(item)}</p>
      <p class="tabular-nums">{item.pair ? 'RAW + JPEG · ' : ''}{fmtSize(item.size)}</p>
    </div>
    <div class="bg-light-50"><ImportStrip {scan} /></div>
  {/if}
</div>
