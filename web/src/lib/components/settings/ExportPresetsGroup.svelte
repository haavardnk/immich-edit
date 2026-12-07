<script lang="ts">
  import ExportPresetSettingsRow from '#lib/components/settings/ExportPresetSettingsRow.svelte';
  import SettingsGroup from '#lib/components/settings/SettingsGroup.svelte';
  import SettingsRow from '#lib/components/settings/SettingsRow.svelte';
  import { reorder, reveal } from '#lib/motion/reveal.ts';
  import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';
  import { exportSettings } from '#lib/panels/export/exportSettings.svelte.ts';
  import { presetLine } from '#lib/panels/export/presetLine.ts';
  import { ensureLibraryLoaded } from '#lib/panels/export/settings.ts';
  import { onMount } from 'svelte';

  const rows = $derived(
    exportPresets.presets.map((preset) => ({ preset, line: presetLine(preset) }))
  );

  $effect(() => {
    if (rows.some(({ line }) => line.immich)) ensureLibraryLoaded(exportSettings.form);
  });

  onMount(() => {
    void exportPresets.ensure();
  });
</script>

<SettingsGroup title="Export presets" anchor="export-presets">
  {#each rows as { preset, line } (preset.id)}
    <div animate:reorder transition:reveal>
      <ExportPresetSettingsRow {preset} summary={line.summary} replaces={line.replaces} />
    </div>
  {:else}
    <SettingsRow label={exportPresets.loaded ? 'No saved presets' : 'Loading…'} muted />
  {/each}
</SettingsGroup>
