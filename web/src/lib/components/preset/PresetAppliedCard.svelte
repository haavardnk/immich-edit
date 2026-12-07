<script lang="ts">
  import SliderRow from '#lib/components/editor/controls/SliderRow.svelte';
  import { PRESET_AMOUNT } from '#lib/editor/params/brush.ts';
  import type { AppliedPreset } from '#lib/stores/editor/presetApplied.svelte.ts';
  import { presetStrip } from '#lib/stores/presetStrip.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { Icon } from '@immich/ui';
  import { mdiInformationOutline } from '@mdi/js';

  let { applied }: { applied: AppliedPreset } = $props();
</script>

<section
  aria-label="Applied preset"
  class="mx-3 flex flex-col gap-1 rounded-xl bg-ghost px-3 pt-1 pb-2"
>
  <p class="flex h-10 items-center gap-2 text-body font-medium text-light-950">
    <span class="truncate">{applied.name}</span>
    <span class="text-label font-normal text-dark/65">applied</span>
  </p>
  <SliderRow
    label="Amount"
    value={applied.amount}
    range={PRESET_AMOUNT}
    onLive={presetStrip.setAmount}
    onCommit={presetStrip.commitAmount}
  />
  {#if presetStrip.keptNote}
    <p class="flex items-start gap-1.5 px-1 text-label text-dark/65" transition:reveal>
      <Icon icon={mdiInformationOutline} size="14px" class="mt-0.5 shrink-0" aria-hidden="true" />
      <span>{presetStrip.keptNote}</span>
    </p>
  {/if}
</section>
