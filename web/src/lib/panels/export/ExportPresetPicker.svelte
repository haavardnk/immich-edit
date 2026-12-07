<script lang="ts">
  import MenuRow from '#lib/components/MenuRow.svelte';
  import { appear, reorder, reveal } from '#lib/motion/reveal.ts';
  import ExportPresetChanges from '#lib/panels/export/ExportPresetChanges.svelte';
  import ExportPresetNoneRow from '#lib/panels/export/ExportPresetNoneRow.svelte';
  import ExportPresetRow from '#lib/panels/export/ExportPresetRow.svelte';
  import PresetNameField from '#lib/panels/export/PresetNameField.svelte';
  import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';
  import type { ReplaceTarget } from '#lib/panels/export/presetExporter.ts';
  import type { PresetRow } from '#lib/panels/export/presetLine.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight, mdiLayersTripleOutline, mdiPlus } from '@mdi/js';
  import { tick } from 'svelte';

  let {
    rows,
    target,
    edited,
    replaceAllowed,
    onapply,
    onseveral
  }: {
    rows: readonly PresetRow[];
    target: ReplaceTarget;
    edited: boolean;
    replaceAllowed: boolean;
    onapply: () => void;
    onseveral: () => void;
  } = $props();

  let list = $state<HTMLElement | null>(null);
  let saveRow = $state<HTMLElement | null>(null);
  let naming = $state(false);

  async function endNaming(): Promise<void> {
    naming = false;
    await tick();
    saveRow?.querySelector<HTMLElement>('button')?.focus();
  }

  async function create(name: string): Promise<void> {
    if (await exportPresets.create(name, target.replaceOriginal && replaceAllowed)) {
      await endNaming();
    }
  }

  async function focusCurrent(): Promise<void> {
    await tick();
    list?.querySelector<HTMLElement>('[aria-current="true"]')?.focus();
  }
</script>

{#if exportPresets.current && edited}
  <div transition:reveal>
    <ExportPresetChanges
      preset={exportPresets.current}
      {target}
      {replaceAllowed}
      onsettled={() => void focusCurrent()}
    />
  </div>
{/if}
<ul bind:this={list} class="py-1" aria-label="Export presets">
  {#if rows.length > 0}
    <li transition:reveal>
      <ExportPresetNoneRow
        current={exportPresets.current === null}
        onapply={() => {
          exportPresets.deselect(target);
          onapply();
        }}
      />
    </li>
  {/if}
  {#each rows as { preset, summary, replaces, saveOnly } (preset.id)}
    <li animate:reorder transition:reveal>
      <ExportPresetRow
        {preset}
        {summary}
        {replaces}
        {saveOnly}
        current={exportPresets.current?.id === preset.id}
        onapply={() => {
          exportPresets.apply(preset, target);
          onapply();
        }}
      />
    </li>
  {:else}
    <li class="px-3 py-1.5 text-xs text-dark/65 touch:px-4 touch:py-3 touch:text-sm">
      {exportPresets.loaded ? 'No saved presets' : 'Loading…'}
    </li>
  {/each}
</ul>
<div bind:this={saveRow} class="border-t border-hairline">
  {#if naming}
    <div class="flex px-3 py-2 touch:px-4">
      <PresetNameField
        ariaLabel="New preset name"
        placeholder="Preset name"
        onsave={create}
        oncancel={() => void endNaming()}
      />
    </div>
  {:else}
    <div in:appear>
      <MenuRow
        icon={mdiPlus}
        label="Save as new preset…"
        aria-label="Save as new preset…"
        class="text-primary"
        onclick={() => (naming = true)}
      />
    </div>
  {/if}
</div>
{#if rows.length > 0}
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
