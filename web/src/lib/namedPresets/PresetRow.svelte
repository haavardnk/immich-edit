<script lang="ts" generics="P extends NamedPreset">
  import PresetActions from '#lib/namedPresets/PresetActions.svelte';
  import PresetNameField from '#lib/namedPresets/PresetNameField.svelte';
  import PresetOption from '#lib/namedPresets/PresetOption.svelte';
  import type { NamedPreset, PresetList } from '#lib/namedPresets/presetNames.ts';
  import { PresetRowEditing } from '#lib/namedPresets/presetRowEditing.svelte.ts';
  import type { ComponentProps } from 'svelte';

  type Option = ComponentProps<typeof PresetOption>;

  let {
    store,
    preset,
    ondefault,
    ...option
  }: {
    store: PresetList<P>;
    preset: P;
    ondefault?: () => void;
  } & Pick<Option, 'details' | 'isDefault' | 'summary' | 'badge' | 'onapply'> = $props();

  let row = $state<HTMLElement | null>(null);
  const editing = new PresetRowEditing(
    () => store,
    () => preset,
    () => row
  );
</script>

{#snippet nameField()}
  <PresetNameField
    presets={store.presets}
    renaming={preset}
    onsave={editing.rename}
    oncancel={() => void editing.end()}
  />
{/snippet}

{#snippet actions()}
  <PresetActions
    name={preset.name}
    hidden={editing.renaming}
    isDefault={option.isDefault}
    {ondefault}
    onrename={editing.start}
    ondelete={() => void editing.remove()}
  />
{/snippet}

<PresetOption
  {...option}
  name={preset.name}
  current={store.current?.id === preset.id}
  heading={editing.renaming ? nameField : undefined}
  {actions}
  bind:element={row}
/>
