<script lang="ts">
  import type { ExportPreset } from '#lib/api/exportPresets.ts';
  import SettingsRow from '#lib/components/settings/SettingsRow.svelte';
  import PresetActions from '#lib/namedPresets/PresetActions.svelte';
  import PresetNameField from '#lib/namedPresets/PresetNameField.svelte';
  import { PresetRowEditing } from '#lib/namedPresets/presetRowEditing.svelte.ts';
  import PresetSummary from '#lib/panels/export/PresetSummary.svelte';
  import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';

  let { preset, summary, replaces }: { preset: ExportPreset; summary: string; replaces: boolean } =
    $props();

  let row = $state<HTMLElement | null>(null);
  const editing = new PresetRowEditing(
    () => exportPresets,
    () => preset,
    () => row
  );
</script>

{#snippet nameField()}
  <PresetNameField
    presets={exportPresets.presets}
    renaming={preset}
    onsave={editing.rename}
    oncancel={() => void editing.end()}
  />
{/snippet}

{#snippet summaryLine()}<PresetSummary {summary} {replaces} />{/snippet}

<SettingsRow
  label={preset.name}
  heading={editing.renaming ? nameField : undefined}
  detail={summaryLine}
  bind:element={row}
>
  <PresetActions
    name={preset.name}
    hidden={editing.renaming}
    onrename={editing.start}
    ondelete={() => void editing.remove()}
  />
</SettingsRow>
