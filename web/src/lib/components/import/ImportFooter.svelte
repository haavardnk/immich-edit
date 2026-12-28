<script lang="ts">
  import ImportNotices from '#lib/components/import/ImportNotices.svelte';
  import ImportStartButton from '#lib/components/import/ImportStartButton.svelte';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { leftOutText, mediaText } from '#lib/import/shots.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { mdiDownload } from '@mdi/js';

  let { scan }: { scan: CardScan } = $props();

  const leftOut = $derived(leftOutText(scan.chosen, importOptions.form.pairs));
</script>

<div class="flex flex-col gap-2 border-t border-hairline px-3 py-3">
  <ImportNotices {scan} class="flex flex-col gap-2" />
  <div>
    <p class="text-label font-semibold text-light-950" aria-live="polite">
      {scan.chosen.length === 0
        ? 'Nothing selected'
        : `${mediaText(scan.chosen)} · ${fmtSize(scan.chosenSize)}`}
    </p>
    <p class="text-caption text-dark/65">
      To your Immich library{leftOut ? ` · ${leftOut} left out` : ''}
    </p>
  </div>
  <ImportStartButton {scan} class="w-full touch:h-11" icon={mdiDownload} />
</div>
