<script lang="ts">
  import type { ExportPreset } from '#lib/api/exportPresets.ts';
  import SettingsRow from '#lib/components/settings/SettingsRow.svelte';
  import ExportPresetActions from '#lib/panels/export/ExportPresetActions.svelte';
  import PresetNameField from '#lib/panels/export/PresetNameField.svelte';
  import PresetSummary from '#lib/panels/export/PresetSummary.svelte';
  import { PresetRowEditing } from '#lib/panels/export/presetRowEditing.svelte.ts';

  let { preset, summary, replaces }: { preset: ExportPreset; summary: string; replaces: boolean } =
    $props();

  let row = $state<HTMLElement | null>(null);
  const editing = new PresetRowEditing(
    () => preset,
    () => row
  );
</script>

{#snippet nameField()}
  <PresetNameField
    initial={preset.name}
    ariaLabel="Preset name"
    except={preset.id}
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
  <ExportPresetActions
    {preset}
    hidden={editing.renaming}
    onrename={editing.start}
    ondelete={() => void editing.remove()}
  />
</SettingsRow>
