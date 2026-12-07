<script lang="ts">
  import RangeSlider from '#lib/components/editor/controls/RangeSlider.svelte';
  import { LOOK_AMOUNT_FULL, LOOK_AMOUNT_MAX } from '#lib/edits/lookAmount.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { Icon } from '@immich/ui';
  import { mdiInformationOutline } from '@mdi/js';

  let {
    amount,
    note = null,
    kept = null,
    onamount,
    onamountcommit
  }: {
    amount: number;
    note?: string | null;
    kept?: string | null;
    onamount: (value: number) => void;
    onamountcommit?: () => void;
  } = $props();
</script>

<div class="flex flex-col text-caption text-dark/65 touch:gap-1">
  <div class="panel-row h-7 items-center touch:h-11 touch:grid-cols-[6rem_minmax(0,1fr)_3.25rem]">
    <span class="editor-compact-label flex items-center gap-1.5 select-none">
      {#if amount !== LOOK_AMOUNT_FULL}
        <span class="hidden size-1.5 rounded-full bg-primary touch:block" aria-hidden="true"></span>
      {/if}
      Amount
    </span>
    <RangeSlider
      label="Preset amount"
      min={0}
      max={LOOK_AMOUNT_MAX}
      step={1}
      defaultValue={LOOK_AMOUNT_FULL}
      value={amount}
      valueText="{amount}%"
      title="Double click to reset"
      oninput={(event) => onamount((event.currentTarget as HTMLInputElement).valueAsNumber)}
      onchange={onamountcommit}
      ondblclick={() => {
        onamount(LOOK_AMOUNT_FULL);
        onamountcommit?.();
      }}
    />
    <span
      class="px-1 text-right font-mono text-micro tabular-nums text-dark/65 touch:rounded touch:bg-light-200 touch:py-1 touch:text-xs touch:text-dark"
    >
      {amount}%
    </span>
  </div>
  {#if note}
    <p class="truncate text-caption text-dark/65 touch:text-label">{note}</p>
  {/if}
  {#if kept}
    <p
      class="flex items-start gap-1.5 text-caption text-dark/65 touch:text-label"
      transition:reveal
    >
      <Icon icon={mdiInformationOutline} size="14px" class="mt-px shrink-0" aria-hidden="true" />
      <span>{kept}</span>
    </p>
  {/if}
</div>
