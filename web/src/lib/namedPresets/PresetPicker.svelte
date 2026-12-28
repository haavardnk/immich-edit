<script lang="ts" generics="P extends NamedPreset">
  import MenuRow from '#lib/components/MenuRow.svelte';
  import { appear, reorder, reveal } from '#lib/motion/reveal.ts';
  import PresetChanges from '#lib/namedPresets/PresetChanges.svelte';
  import PresetNameField from '#lib/namedPresets/PresetNameField.svelte';
  import type { NamedPreset, PresetList } from '#lib/namedPresets/presetNames.ts';
  import { mdiPlus } from '@mdi/js';
  import { tick, type Snippet } from 'svelte';

  let {
    store,
    label,
    edited,
    none,
    row,
    oncreate,
    onrevert,
    onupdate
  }: {
    store: PresetList<P>;
    label: string;
    edited: boolean;
    none?: Snippet;
    row: Snippet<[P]>;
    oncreate: (name: string) => Promise<boolean>;
    onrevert: (preset: P) => void;
    onupdate: (preset: P) => Promise<boolean>;
  } = $props();

  let list = $state<HTMLElement | null>(null);
  let saveRow = $state<HTMLElement | null>(null);
  let naming = $state(false);
  const changed = $derived(edited ? store.current : null);

  async function endNaming(): Promise<void> {
    naming = false;
    await tick();
    saveRow?.querySelector<HTMLElement>('button')?.focus();
  }

  async function create(name: string): Promise<void> {
    if (await oncreate(name)) await endNaming();
  }

  async function focusCurrent(): Promise<void> {
    await tick();
    list?.querySelector<HTMLElement>('[aria-current="true"]')?.focus();
  }
</script>

{#if changed}
  <div transition:reveal>
    <PresetChanges
      name={changed.name}
      onrevert={() => onrevert(changed)}
      onupdate={() => onupdate(changed)}
      onsettled={() => void focusCurrent()}
    />
  </div>
{/if}
<ul bind:this={list} class="py-1" aria-label={label}>
  {#if none && store.presets.length > 0}
    <li transition:reveal>{@render none()}</li>
  {/if}
  {#each store.presets as preset (preset.id)}
    <li animate:reorder transition:reveal>{@render row(preset)}</li>
  {:else}
    <li class="px-3 py-1.5 text-xs text-dark/65 touch:px-4 touch:py-3 touch:text-sm">
      {store.loaded ? 'No saved presets' : 'Loading…'}
    </li>
  {/each}
</ul>
<div bind:this={saveRow} class="border-t border-hairline">
  {#if naming}
    <div class="flex px-3 py-2 touch:px-4">
      <PresetNameField presets={store.presets} onsave={create} oncancel={() => void endNaming()} />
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
