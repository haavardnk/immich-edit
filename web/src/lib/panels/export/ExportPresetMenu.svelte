<script lang="ts">
  import Popover from '#lib/components/Popover.svelte';
  import { push } from '#lib/motion/push.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { Badge, Button, Icon } from '@immich/ui';
  import { mdiMenuDown } from '@mdi/js';
  import { onMount, tick } from 'svelte';
  import ExportPresetPicker from '#lib/panels/export/ExportPresetPicker.svelte';
  import ExportPresetTicks from '#lib/panels/export/ExportPresetTicks.svelte';
  import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';
  import { exportSettings } from '#lib/panels/export/exportSettings.svelte.ts';
  import type { PresetExporter } from '#lib/panels/export/presetExporter.ts';
  import { presetRows } from '#lib/panels/export/presetLine.ts';
  import { presetUsesLibrary, replaceToSave } from '#lib/panels/export/presetState.ts';
  import { ensureLibraryLoaded } from '#lib/panels/export/settings.ts';

  let {
    exporter,
    fill = false,
    align = 'start'
  }: {
    exporter: PresetExporter;
    fill?: boolean;
    align?: 'start' | 'end';
  } = $props();

  let open = $state(false);
  let ticking = $state(false);
  let pane = $state<HTMLElement | null>(null);

  const rows = $derived(presetRows(exportPresets.presets, exporter.shareHints));
  const name = $derived(exportPresets.current?.name ?? 'No preset');
  const tone = $derived(exportPresets.current ? 'text-light-950' : 'text-dark/65');
  const size = $derived(
    fill
      ? 'h-7 w-full px-2.5 text-xs touch:h-12 touch:rounded-lg touch:px-3.5 touch:text-sm'
      : 'h-11 max-w-56 rounded-lg px-3 text-sm'
  );
  const replaceAllowed = $derived(exporter.scope.replaceReason === null);
  const edited = $derived(
    exportPresets.edited(
      replaceToSave(exportPresets.current, exporter.replaceOriginal, replaceAllowed)
    )
  );
  const anyImmich = $derived(
    exportPresets.presets.some((preset) => preset.destination === 'immich')
  );

  onMount(() => {
    void exportPresets.ensure();
  });

  const needsLibrary = $derived((open && anyImmich) || presetUsesLibrary(exportPresets.current));

  $effect(() => {
    if (needsLibrary) ensureLibraryLoaded(exportSettings.form);
  });

  function onOpenChange(next: boolean): void {
    if (next) ticking = exporter.presets.picked.length > 0;
    open = next;
  }

  async function switchTo(next: boolean): Promise<void> {
    push(pane, next ? 'forward' : 'back', () => (ticking = next));
    await tick();
    pane
      ?.querySelector<HTMLElement>(next ? '[data-preset-back]' : '[data-preset-several]')
      ?.focus();
  }
</script>

<Popover
  {open}
  {onOpenChange}
  {align}
  appearance="panel"
  contentClass="w-md"
  sheetClass="p-0"
  title="Export presets"
  tooltip="Export presets"
>
  {#snippet trigger(props)}
    <Button
      size="tiny"
      variant="ghost"
      color="secondary"
      class="min-w-0 justify-start gap-1.5 rounded-sm bg-ghost font-medium hover:bg-light-200 {size} {tone}"
      title=""
      aria-label="Export preset: {name}{edited ? ', Edited' : ''}"
      {...props}
    >
      <span class="min-w-0 truncate">{name}</span>
      {#if edited}
        <span transition:appear class="flex shrink-0">
          <Badge size="tiny" color="secondary">Edited</Badge>
        </span>
      {/if}
      <Icon icon={mdiMenuDown} size="16px" class="ms-auto shrink-0" aria-hidden="true" />
    </Button>
  {/snippet}
  <div bind:this={pane} class="relative">
    {#key ticking}
      <div>
        {#if ticking}
          <ExportPresetTicks
            {exporter}
            {rows}
            onback={() => void switchTo(false)}
            onexported={() => (open = false)}
          />
        {:else}
          <div class="px-3 pt-2 text-xs font-medium text-dark touch:hidden">Export presets</div>
          <ExportPresetPicker
            {rows}
            target={exporter}
            {edited}
            {replaceAllowed}
            onapply={() => (open = false)}
            onseveral={() => void switchTo(true)}
          />
        {/if}
      </div>
    {/key}
  </div>
</Popover>
