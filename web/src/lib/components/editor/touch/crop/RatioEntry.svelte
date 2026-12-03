<script lang="ts">
  import type { CropRatio } from '#lib/api/preferences.ts';
  import Chip from '#lib/components/chips/Chip.svelte';
  import { CHIP_SCROLL } from '#lib/components/editor/touch/chips.ts';
  import TextInput from '#lib/components/TextInput.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import { preferences } from '#lib/stores/preferences.svelte.ts';
  import {
    isPresetRatio,
    longSideFirst,
    PRESET_RATIOS,
    ratioKey,
    ratioLabel
  } from '#lib/panels/geometry/aspects.ts';
  import { isPicked, isSavedRatio } from '#lib/panels/geometry/ratioActions.ts';
  import { ratioEntry, type RatioSide } from '#lib/panels/geometry/ratioEntry.svelte.ts';
  import { IconButton } from '@immich/ui';
  import { mdiBookmarkOutline, mdiBookmarkRemoveOutline, mdiSwapHorizontal } from '@mdi/js';
  import { keepFocus } from '../keypadPanel';

  const typed = $derived(ratioEntry.typed);
  const savable = $derived(typed && !isPresetRatio(typed) ? longSideFirst(typed) : null);
  const saved = $derived(savable !== null && isSavedRatio(savable));
  const savedRatios = $derived(preferences.savedRatios);
  const saveLabel = $derived(saved ? 'Remove ratio' : 'Save ratio');
  const inputs = $state<Record<RatioSide, HTMLInputElement | null>>({ width: null, height: null });

  $effect(() => {
    inputs[ratioEntry.side]?.focus({ preventScroll: true });
  });

  function toggleSave(): void {
    if (!savable) return;
    if (saved) {
      void preferences.removeCropRatio(savable);
      return;
    }
    ratioEntry.apply();
    void preferences.saveCropRatio(savable);
  }

  function onFieldKey(e: KeyboardEvent): void {
    if (e.key === 'Enter') {
      e.preventDefault();
      ratioEntry.close(true);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      ratioEntry.close(false);
    } else if (e.key === ':') {
      e.preventDefault();
      ratioEntry.side = 'height';
    }
  }
</script>

{#snippet chip(ratio: CropRatio, fill: boolean)}
  <Chip
    pressed={isPicked(ratio)}
    onPressedChange={() => ratioEntry.pick(ratio)}
    class={fill ? 'w-full min-w-0 px-0 touch:px-0' : ''}
  >
    {ratioLabel(ratio)}
  </Chip>
{/snippet}

{#snippet field(which: RatioSide, label: string)}
  <div
    class="relative min-w-0 flex-1 rounded-xl {ratioEntry.side === which
      ? 'outline-2 outline-primary'
      : ''}"
  >
    <span
      class="pointer-events-none absolute top-1/2 left-3 z-10 -translate-y-1/2 text-label text-dark/65"
      aria-hidden="true"
    >
      {label}
    </span>
    <TextInput
      bind:ref={inputs[which]}
      inputmode="none"
      autocomplete="off"
      class="h-11 w-full rounded-xl bg-light-100! [&_input]:ps-16 [&_input]:pe-3 [&_input]:text-right [&_input]:font-mono [&_input]:text-base [&_input]:tabular-nums"
      aria-label="Ratio {label.toLowerCase()}"
      value={ratioEntry.sides[which]}
      onfocus={() => (ratioEntry.side = which)}
      oninput={(e) => ratioEntry.type(which, e.currentTarget.value)}
      onkeydown={onFieldKey}
    />
  </div>
{/snippet}

<section
  aria-label="Custom ratio"
  data-ratio-entry
  class="flex shrink-0 flex-col gap-2 px-3 pt-1 pb-3"
  in:appear
>
  <div class="flex items-center gap-1.5">
    <div
      role="group"
      class="grid min-w-0 flex-1 gap-1.5 py-1"
      style:grid-template-columns="repeat({PRESET_RATIOS.length}, minmax(0, 1fr))"
      aria-label="Presets"
    >
      {#each PRESET_RATIOS as ratio (ratioKey(ratio))}
        {@render chip(ratio, true)}
      {/each}
    </div>
    <IconButton
      size="medium"
      variant="ghost"
      color="secondary"
      shape="round"
      class="shrink-0 bg-ghost"
      icon={saved ? mdiBookmarkRemoveOutline : mdiBookmarkOutline}
      title={saveLabel}
      aria-label={saveLabel}
      disabled={!savable}
      onpointerdown={keepFocus}
      onclick={toggleSave}
    />
  </div>
  {#if savedRatios.length}
    <div role="group" class="-mx-3 -my-1 flex gap-1.5 px-3 {CHIP_SCROLL}" aria-label="Saved">
      {#each savedRatios as ratio (ratioKey(ratio))}
        {@render chip(ratio, false)}
      {/each}
    </div>
  {/if}
  <div class="flex items-center gap-2">
    {@render field('width', 'Width')}
    <IconButton
      size="large"
      variant="ghost"
      color="secondary"
      class="size-11 shrink-0 rounded-xl bg-light-200"
      icon={mdiSwapHorizontal}
      title="Swap width and height"
      aria-label="Swap width and height"
      onpointerdown={keepFocus}
      onclick={ratioEntry.swap}
    />
    {@render field('height', 'Height')}
  </div>
</section>
