<script lang="ts">
  import { selection } from '#lib/stores/selection.svelte.ts';
  import { presets } from '#lib/stores/presets.svelte.ts';
  import type { ApplyPresetOptions, Job } from '#lib/api/jobs.ts';
  import type { Preset } from '#lib/api/presets.ts';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { presetSections } from '#lib/browse/bulk/presetSections.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { defaultApplyOptions } from '#lib/edits/applyPreset.ts';
  import SearchField from '#lib/components/SearchField.svelte';
  import PresetApplyOptions from '#lib/components/preset/ApplyOptions.svelte';
  import { Button, Icon } from '@immich/ui';
  import { mdiCheck } from '@mdi/js';

  let { onApplied }: { onApplied?: (job: Job) => void } = $props();

  let presetId = $state<string | null>(null);
  let query = $state('');
  let applyOptions = $state<ApplyPresetOptions>(defaultApplyOptions());
  $effect(() => {
    if (!presets.loaded && !presets.loading) void presets.load();
  });

  $effect(() => {
    if (presetId && !presets.presets.some((p) => p.id === presetId)) presetId = null;
  });

  const chosen = $derived(presets.presets.find((p) => p.id === presetId) ?? null);
  const sections = $derived(presetSections(presets.presets, query));
  const blocked = $derived(!chosen || bulkActions.metaBusy || selection.count === 0);
  const heading = 'section-label px-3 pt-3 pb-1 text-dark/65 touch:px-4';

  async function submit(): Promise<void> {
    if (!presetId || blocked) return;
    const job = await bulkActions.applyPreset(presetId, $state.snapshot(applyOptions));
    if (job) onApplied?.(job);
  }

  function applyOnEnter(event: KeyboardEvent): void {
    if (event.key !== 'Enter' || blocked) return;
    event.preventDefault();
    void submit();
  }
</script>

{#snippet row(preset: Preset)}
  {@const pressed = preset.id === presetId}
  <button
    type="button"
    aria-pressed={pressed}
    class="flex h-10 w-full flex-none items-center gap-2.5 border-b border-hairline px-3 text-left outline-none hover:bg-subtle focus-visible:bg-subtle touch:h-14 touch:gap-3 touch:px-4 {pressed
      ? 'bg-primary/10'
      : ''}"
    onclick={() => (presetId = pressed ? null : preset.id)}
  >
    <span class="min-w-0 flex-1 truncate text-label text-light-950 touch:text-body">
      {preset.name}
    </span>
    {#if pressed}
      <Icon icon={mdiCheck} size="16px" class="shrink-0 text-primary" aria-hidden="true" />
    {/if}
  </button>
{/snippet}

{#if presets.presets.length === 0}
  <div class="px-3 py-3 text-xs text-dark/65 touch:px-0">No presets yet</div>
{:else}
  <div class="flex flex-1 flex-col" data-bulk-pick>
    <div class="sticky top-0 z-10 bg-light-100 touch:bg-light-50 px-3 pt-2 pb-1 touch:px-0">
      <SearchField bind:value={query} label="Search presets" onkeydown={applyOnEnter} />
    </div>
    <div class="flex flex-col [&>:last-child]:border-b-0">
      {#each sections as section (section.key)}
        <div class={heading}>{section.title}</div>
        {#each section.items as preset (preset.id)}
          {@render row(preset)}
        {/each}
      {:else}
        <div class="px-3 py-3 text-caption text-dark/65 touch:px-4">No matching presets</div>
      {/each}
    </div>
    <div
      class="sticky bottom-0 z-10 mt-auto flex flex-col border-t border-hairline bg-light-100 touch:bg-light-50 px-3 py-2 touch:px-0 touch:py-3"
    >
      {#if chosen}
        <div class="pb-2" transition:reveal>
          <PresetApplyOptions bind:options={applyOptions} inline />
        </div>
      {/if}
      <div class="flex items-center gap-3">
        <span
          class="min-w-0 flex-1 truncate text-label touch:text-sm {chosen
            ? 'text-light-950'
            : 'text-dark/65'}"
        >
          {chosen?.name ?? 'No preset chosen'}
        </span>
        <Button
          size="small"
          color="primary"
          class="h-8 px-4 touch:h-12 touch:flex-1"
          aria-label={chosen ? `Apply ${chosen.name} to ${selection.count}` : 'Apply'}
          loading={bulkActions.busy}
          disabled={blocked}
          onclick={() => void submit()}
        >
          Apply
        </Button>
      </div>
    </div>
  </div>
{/if}
