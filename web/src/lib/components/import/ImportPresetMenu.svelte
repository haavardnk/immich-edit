<script lang="ts">
  import Popover from '#lib/components/Popover.svelte';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import { optionsText } from '#lib/import/optionsText.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import PresetOption from '#lib/namedPresets/PresetOption.svelte';
  import PresetPicker from '#lib/namedPresets/PresetPicker.svelte';
  import PresetRow from '#lib/namedPresets/PresetRow.svelte';
  import { Badge, Button, Icon } from '@immich/ui';
  import { mdiMenuDown } from '@mdi/js';

  let open = $state(false);

  const name = $derived(importOptions.current?.name ?? 'No preset');
</script>

<Popover
  {open}
  onOpenChange={(next) => (open = next)}
  align="end"
  appearance="panel"
  contentClass="w-80"
  sheetClass="p-0"
  title="Import presets"
  tooltip="Import presets"
>
  {#snippet trigger(props)}
    <Button
      size="tiny"
      variant="ghost"
      color="secondary"
      class="h-7 touch:h-11 touch:rounded-lg touch:text-sm w-full min-w-0 justify-start gap-1.5 rounded-sm bg-ghost px-2.5 text-xs font-medium hover:bg-light-200 {importOptions.current
        ? 'text-light-950'
        : 'text-dark/65'}"
      title=""
      aria-label="Import preset: {name}{importOptions.edited ? ', Edited' : ''}"
      {...props}
    >
      <span class="min-w-0 truncate">{name}</span>
      {#if importOptions.edited}
        <span transition:appear class="flex shrink-0">
          <Badge size="tiny" color="secondary">Edited</Badge>
        </span>
      {/if}
      <Icon icon={mdiMenuDown} size="16px" class="ms-auto shrink-0" aria-hidden="true" />
    </Button>
  {/snippet}
  <div class="px-3 pt-2 text-xs font-medium text-dark touch:hidden">Import presets</div>
  <PresetPicker
    store={importOptions}
    label="Import presets"
    edited={importOptions.edited}
    oncreate={importOptions.create}
    onrevert={importOptions.apply}
    onupdate={importOptions.update}
  >
    {#snippet none()}
      <PresetOption
        name="No preset"
        details="App default settings"
        current={importOptions.current === null}
        onapply={() => {
          importOptions.deselect();
          open = false;
        }}
      />
    {/snippet}
    {#snippet row(preset)}
      <PresetRow
        store={importOptions}
        {preset}
        details={optionsText(preset.options)}
        onapply={() => {
          importOptions.apply(preset);
          open = false;
        }}
      />
    {/snippet}
  </PresetPicker>
</Popover>
