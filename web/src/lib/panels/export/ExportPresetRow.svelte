<script lang="ts">
  import type { ExportPreset } from '#lib/api/exportPresets.ts';
  import TruncationTooltip from '#lib/components/TruncationTooltip.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import ExportPresetActions from '#lib/panels/export/ExportPresetActions.svelte';
  import PresetNameField from '#lib/panels/export/PresetNameField.svelte';
  import PresetSummary from '#lib/panels/export/PresetSummary.svelte';
  import { summaryText } from '#lib/panels/export/presetLine.ts';
  import { PresetRowEditing } from '#lib/panels/export/presetRowEditing.svelte.ts';
  import { Badge, Button, Icon } from '@immich/ui';
  import { mdiCheck } from '@mdi/js';
  import { mergeProps } from 'bits-ui';

  let {
    preset,
    summary,
    replaces,
    saveOnly,
    current,
    onapply
  }: {
    preset: ExportPreset;
    summary: string;
    replaces: boolean;
    saveOnly: boolean;
    current: boolean;
    onapply: () => void;
  } = $props();

  const uid = $props.id();
  let row = $state<HTMLElement | null>(null);
  const editing = new PresetRowEditing(
    () => preset,
    () => row
  );
</script>

<div
  bind:this={row}
  class="flex min-h-11 items-center gap-2.5 ps-3 pe-1 transition-colors duration-fast touch:min-h-15 touch:gap-3 touch:ps-4 {current
    ? 'bg-primary/10'
    : 'hover:bg-light-950/5'}"
>
  <span class="flex w-4 shrink-0 justify-center text-primary touch:w-5" aria-hidden="true">
    {#if current}
      <span in:appear class="flex"><Icon icon={mdiCheck} size="16px" /></span>
    {/if}
  </span>
  {#if editing.renaming}
    <div class="flex min-w-0 flex-1 py-1.5">
      <PresetNameField
        initial={preset.name}
        ariaLabel="Preset name"
        except={preset.id}
        onsave={editing.rename}
        oncancel={() => void editing.end()}
      />
    </div>
  {:else}
    <div in:appear class="flex min-w-0 flex-1 items-center gap-2.5 touch:gap-3">
      <TruncationTooltip text="{preset.name}: {summaryText({ replaces, summary })}">
        {#snippet child({ props })}
          <Button
            {...mergeProps(props, {
              onclick: onapply,
              'aria-describedby': preset.is_default
                ? `${uid}-summary ${uid}-default`
                : `${uid}-summary`
            })}
            type="button"
            size="tiny"
            variant="ghost"
            color="secondary"
            class="h-auto min-w-0 flex-1 flex-col items-stretch gap-0 rounded-none px-0 py-1.5 text-start font-normal hover:bg-transparent touch:py-2"
            aria-current={current ? 'true' : undefined}
          >
            <span data-truncate class="block truncate text-xs text-dark touch:text-body">
              {preset.name}
            </span>
            <span
              id="{uid}-summary"
              data-truncate
              aria-hidden="true"
              class="block truncate text-micro text-dark/65 touch:text-xs"
            >
              <PresetSummary {summary} {replaces} />
            </span>
          </Button>
        {/snippet}
      </TruncationTooltip>
      {#if preset.is_default}
        <span id="{uid}-default" transition:appear class="flex shrink-0">
          <Badge size="tiny" color="primary">Default</Badge>
        </span>
      {/if}
      {#if saveOnly}
        <Badge size="tiny" color="warning" class="shrink-0">Save only</Badge>
      {/if}
    </div>
  {/if}
  <ExportPresetActions
    {preset}
    hidden={editing.renaming}
    defaultable
    onrename={editing.start}
    ondelete={() => void editing.remove()}
  />
</div>
