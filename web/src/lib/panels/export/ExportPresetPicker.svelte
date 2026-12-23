<script lang="ts">
  import MenuRow from '#lib/components/MenuRow.svelte';
  import { reveal } from '#lib/motion/reveal.ts';
  import PresetOption from '#lib/namedPresets/PresetOption.svelte';
  import PresetPicker from '#lib/namedPresets/PresetPicker.svelte';
  import PresetRow from '#lib/namedPresets/PresetRow.svelte';
  import PresetSummary from '#lib/panels/export/PresetSummary.svelte';
  import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';
  import type { ReplaceTarget } from '#lib/panels/export/presetExporter.ts';
  import { presetRow, summaryText } from '#lib/panels/export/presetLine.ts';
  import { replaceToSave } from '#lib/panels/export/presetState.ts';
  import { Badge, Icon } from '@immich/ui';
  import { mdiChevronRight, mdiLayersTripleOutline } from '@mdi/js';

  let {
    target,
    edited,
    replaceAllowed,
    shareHints,
    onapply,
    onseveral
  }: {
    target: ReplaceTarget;
    edited: boolean;
    replaceAllowed: boolean;
    shareHints: boolean;
    onapply: () => void;
    onseveral: () => void;
  } = $props();
</script>

<PresetPicker
  store={exportPresets}
  label="Export presets"
  {edited}
  oncreate={(name) => exportPresets.create(name, target.replaceOriginal && replaceAllowed)}
  onrevert={(preset) => exportPresets.apply(preset, target)}
  onupdate={(preset) =>
    exportPresets.update(preset, replaceToSave(preset, target.replaceOriginal, replaceAllowed))}
>
  {#snippet none()}
    <PresetOption
      name="No preset"
      details="App default settings"
      current={exportPresets.current === null}
      onapply={() => {
        exportPresets.deselect(target);
        onapply();
      }}
    />
  {/snippet}
  {#snippet row(preset)}
    {@const line = presetRow(preset, shareHints)}
    {#snippet summary()}<PresetSummary {...line} />{/snippet}
    {#snippet badge()}
      {#if line.saveOnly}
        <Badge size="tiny" color="warning" class="shrink-0">Save only</Badge>
      {/if}
    {/snippet}
    <PresetRow
      store={exportPresets}
      {preset}
      details={summaryText(line)}
      isDefault={preset.is_default}
      {summary}
      {badge}
      ondefault={() => void exportPresets.setDefault(preset.is_default ? null : preset)}
      onapply={() => {
        exportPresets.apply(preset, target);
        onapply();
      }}
    />
  {/snippet}
</PresetPicker>
{#if exportPresets.presets.length > 0}
  <div transition:reveal class="border-t border-hairline">
    <MenuRow
      icon={mdiLayersTripleOutline}
      label="Export with several presets"
      aria-label="Export with several presets"
      data-preset-several
      onclick={onseveral}
    >
      <Icon icon={mdiChevronRight} size="14px" class="shrink-0 opacity-70" aria-hidden="true" />
    </MenuRow>
  </div>
{/if}
