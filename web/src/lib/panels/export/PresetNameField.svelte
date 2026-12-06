<script lang="ts">
  import NameField from '#lib/components/NameField.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';
  import {
    MAX_PRESET_NAME,
    presetNameTaken,
    takenNameReason
  } from '#lib/panels/export/presetState.ts';

  let {
    initial = '',
    ariaLabel,
    placeholder,
    except = null,
    onsave,
    oncancel
  }: {
    initial?: string;
    ariaLabel: string;
    placeholder?: string;
    except?: string | null;
    onsave: (name: string) => Promise<void>;
    oncancel: () => void;
  } = $props();

  function validate(name: string): string | null {
    return presetNameTaken(exportPresets.presets, name, except) ? takenNameReason(name) : null;
  }
</script>

<div in:appear class="flex min-w-0 flex-1">
  <NameField
    {initial}
    {ariaLabel}
    {placeholder}
    {validate}
    maxlength={MAX_PRESET_NAME}
    {onsave}
    {oncancel}
  />
</div>
