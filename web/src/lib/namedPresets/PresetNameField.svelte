<script lang="ts">
  import NameField from '#lib/components/NameField.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import { presetNameTaken, type NamedPreset } from '#lib/namedPresets/presetNames.ts';

  let {
    presets,
    renaming = null,
    onsave,
    oncancel
  }: {
    presets: readonly NamedPreset[];
    renaming?: NamedPreset | null;
    onsave: (name: string) => Promise<void>;
    oncancel: () => void;
  } = $props();

  function validate(name: string): string | null {
    const taken = presetNameTaken(presets, name, renaming?.id);
    return taken ? `You already have a preset called ${name.trim()}` : null;
  }
</script>

<div in:appear class="flex min-w-0 flex-1">
  <NameField
    initial={renaming?.name ?? ''}
    ariaLabel={renaming ? 'Preset name' : 'New preset name'}
    placeholder={renaming ? undefined : 'Preset name'}
    {validate}
    maxlength={80}
    {onsave}
    {oncancel}
  />
</div>
