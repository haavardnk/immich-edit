<script lang="ts">
  import ImportPhoto from '#lib/components/import/ImportPhoto.svelte';
  import ImportStrip from '#lib/components/import/ImportStrip.svelte';
  import { pictures } from '#lib/import/pictures.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { cameraLine, shotLabel, type ImportItem } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { fmtSize } from '#lib/utils/exif.ts';
  import { Icon, IconButton, Tooltip } from '@immich/ui';
  import {
    mdiCheckCircle,
    mdiChevronLeft,
    mdiChevronRight,
    mdiCircleOutline,
    mdiImageOutline
  } from '@mdi/js';
  import { mergeProps } from 'bits-ui';
  import { untrack } from 'svelte';

  let { scan, item }: { scan: CardScan; item: ImportItem } = $props();

  let shown = $state.raw<{ file: File; src: string | null } | null>(null);
  let playable = $state(true);

  const file = $derived(item.look.file);
  const index = $derived(Math.max(0, importView.index));
  const checked = $derived(scan.selection.has(item.id));
  const checkLabel = $derived(
    hint(checked ? 'Leave out this photo' : 'Select this photo', 'importCheck')
  );
  const src = $derived(shown?.file === file ? shown.src : pictures.held(item));
  const missing = $derived(shown?.file === file && shown.src === null);
  const unreachable = $derived(scan.removed && (!src || missing));
  const edge =
    'absolute top-1/2 -translate-y-1/2 bg-black/40 text-white transition-opacity duration-base hover:bg-black/70';

  $effect(() => {
    if (scan.removed) return;
    const wanted = file;
    let made: string | null = null;
    let stopped = false;
    playable = true;
    void pictures.large(untrack(() => item)).then((found) => {
      if (stopped) {
        if (found) URL.revokeObjectURL(found);
        return;
      }
      made = found;
      shown = { file: wanted, src: found };
    });
    return () => {
      stopped = true;
      if (made) URL.revokeObjectURL(made);
    };
  });
</script>

<div class="flex h-full min-w-0 flex-col" data-testid="import-preview">
  <div class="relative min-h-0 flex-1">
    <div class="h-full w-full p-2">
      {#key item.id}
        {#if missing || unreachable || (item.video && !playable)}
          <div
            in:appear
            class="flex h-full flex-col items-center justify-center gap-2 text-sm text-dark/65"
          >
            <Icon icon={mdiImageOutline} size="40px" aria-hidden="true" />
            {unreachable
              ? 'The file can no longer be read.'
              : item.video
                ? 'This browser cannot play the video.'
                : 'The file holds no preview.'}
          </div>
        {:else if item.video}
          <video
            in:appear
            src={shown?.file === file ? shown.src : undefined}
            controls
            playsinline
            aria-label={item.name}
            class="h-full w-full object-contain"
            onerror={() => (playable = false)}
          >
            <track kind="captions" />
          </video>
        {:else if src}
          <ImportPhoto {src} alt={item.name} />
        {/if}
      {/key}
    </div>
    {#if index > 0}
      <IconButton
        size="medium"
        variant="ghost"
        color="secondary"
        shape="round"
        class="{edge} left-2"
        icon={mdiChevronLeft}
        title={hint('Previous', 'importStep')}
        aria-label="Previous"
        onclick={() => importView.step(-1)}
      />
    {/if}
    {#if index < importView.items.length - 1}
      <IconButton
        size="medium"
        variant="ghost"
        color="secondary"
        shape="round"
        class="{edge} right-2"
        icon={mdiChevronRight}
        title={hint('Next', 'importStep')}
        aria-label="Next"
        onclick={() => importView.step(1)}
      />
    {/if}
  </div>
  <div class="flex items-center gap-3 border-t border-hairline px-3 py-2">
    <Tooltip text={checkLabel}>
      {#snippet child({ props })}
        <button
          {...mergeProps(props, {
            type: 'button' as const,
            'aria-label': 'Select',
            'aria-pressed': checked,
            onclick: importView.toggle,
            class: `flex size-6 shrink-0 items-center justify-center rounded-full outline-none transition-colors duration-fast focus-visible:ring-2 focus-visible:ring-primary ${checked ? 'text-primary' : 'text-dark/65 hover:text-dark'}`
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
      {fmtSize(item.size)} · {index + 1} of {importView.items.length}
    </p>
  </div>
  <ImportStrip {scan} />
</div>
