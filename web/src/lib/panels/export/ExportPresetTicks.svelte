<script lang="ts">
  import TruncationTooltip from '#lib/components/TruncationTooltip.svelte';
  import { reveal } from '#lib/motion/reveal.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Badge, Button, Checkbox, IconButton } from '@immich/ui';
  import { mdiChevronLeft, mdiLayersTripleOutline } from '@mdi/js';
  import { mergeProps } from 'bits-ui';
  import EarlierExport from '#lib/panels/export/EarlierExport.svelte';
  import PresetSummary from '#lib/panels/export/PresetSummary.svelte';
  import { summaryText } from '#lib/panels/export/presetLine.ts';
  import type { PresetExporter } from '#lib/panels/export/presetExporter.ts';
  import type { PresetRow } from '#lib/panels/export/presetLine.ts';

  let {
    exporter,
    rows,
    onback,
    onexported
  }: {
    exporter: PresetExporter;
    rows: readonly PresetRow[];
    onback: () => void;
    onexported: () => void;
  } = $props();

  const uid = $props.id();
  const selection = $derived(exporter.presets);

  async function run(): Promise<void> {
    if (await exporter.exportPresets()) onexported();
  }
</script>

<div class="flex items-center gap-1 ps-1 pe-3 pt-1 touch:ps-2">
  <IconButton
    size="tiny"
    variant="ghost"
    color="secondary"
    shape="round"
    class="touch:size-11"
    icon={mdiChevronLeft}
    title="Back"
    aria-label="Back to presets"
    data-preset-back
    onclick={onback}
  />
  <span class="text-xs font-medium text-dark touch:text-sm">Export with several presets</span>
</div>
<ul class="py-1" aria-label="Export presets">
  {#each rows as { preset, summary, replaces, saveOnly: onlySave } (preset.id)}
    {@const checkId = `${uid}-${preset.id}`}
    {@const summaryId = `${checkId}-summary`}
    <li
      class="flex min-h-11 items-center gap-2.5 ps-3 pe-3 transition-colors duration-fast touch:min-h-15 touch:gap-3 touch:ps-4 touch:pe-4 {selection.has(
        preset.id
      )
        ? 'bg-primary/10'
        : 'hover:bg-light-950/5'}"
    >
      <Checkbox
        id={checkId}
        size="tiny"
        aria-label="Export with {preset.name}"
        aria-describedby={summaryId}
        bind:checked={() => selection.has(preset.id), (on) => selection.toggle(preset.id, on)}
      />
      <TruncationTooltip text="{preset.name}: {summaryText({ replaces, summary })}">
        {#snippet child({ props })}
          <label
            {...mergeProps(props, {
              for: checkId,
              tabindex: -1,
              class: 'min-w-0 flex-1 cursor-pointer py-1.5 select-none touch:py-2'
            })}
          >
            <span data-truncate class="block truncate text-xs text-dark touch:text-body">
              {preset.name}
            </span>
            <span
              id={summaryId}
              data-truncate
              class="block truncate text-micro text-dark/65 touch:text-xs"
            >
              <PresetSummary {summary} {replaces} />
            </span>
          </label>
        {/snippet}
      </TruncationTooltip>
      {#if onlySave}
        <Badge size="tiny" color="warning" class="shrink-0">Save only</Badge>
      {/if}
    </li>
  {/each}
</ul>
{#if exporter.presetQuery}
  <EarlierExport
    earlier={exporter.earlierPresets}
    query={exporter.presetQuery}
    replaceReason={exporter.scope.conflictReason}
    class="mx-3 mb-2 touch:mx-4"
  />
{/if}
{#if selection.picked.length > 0}
  <div
    transition:reveal
    class="sticky bottom-0 flex items-center gap-2 border-t border-hairline bg-light-100 px-3 py-2 touch:px-4 touch:py-3"
  >
    <span
      class="min-w-0 flex-1 text-caption leading-tight transition-colors duration-base touch:text-xs {selection.replaceConflict
        ? 'text-warning-800'
        : 'text-dark/65'}"
    >
      {selection.note}
    </span>
    <Button
      size="tiny"
      variant="ghost"
      color="secondary"
      class="touch:min-h-11 touch:text-sm"
      onclick={selection.clear}
    >
      Clear
    </Button>
    <Button
      size="tiny"
      color="primary"
      class="touch:min-h-11 touch:text-sm"
      leadingIcon={mdiLayersTripleOutline}
      loading={exporter.exportingPresets}
      disabled={exporter.exportingPresets || selection.blocked}
      onclick={() => void run()}
    >
      Export with {countOf(selection.picked.length, 'preset')}
    </Button>
  </div>
{/if}
