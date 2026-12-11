<script lang="ts">
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import { reveal } from '#lib/motion/reveal.ts';
  import { exportSettings } from '#lib/panels/export/exportSettings.svelte.ts';
  import { spaceLabel } from '#lib/panels/export/settings.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { reachesBeyondScreen, screenSpace } from '#lib/utils/colorGamut.ts';
  import { MediaQuery } from 'svelte/reactivity';

  const wideGamut = new MediaQuery('color-gamut: p3');
  const space = $derived(spaceLabel(exportSettings.form.colorSpace));
  const beyond = $derived(
    editor.softProof && reachesBeyondScreen(exportSettings.form.colorSpace, wideGamut.current)
  );
</script>

<div class="flex flex-col gap-1.5 px-3 pb-2">
  <span class="section-label pt-1.5 text-dark/65">Soft proof</span>
  <CheckboxRow
    label="Soft proof"
    class="text-xs"
    checked={editor.softProof}
    onChange={editor.toggleSoftProof}
  >
    <span class="text-dark/65">{` · ${space}`}</span>
  </CheckboxRow>
  <CheckboxRow
    label="Show gamut warning"
    class="text-xs"
    checked={editor.gamutWarn}
    onChange={editor.toggleGamutWarn}
  />
  {#if beyond}
    <p
      transition:reveal
      class="w-0 min-w-full ps-5 text-caption leading-snug text-dark/65 touch:ps-7.5 touch:text-sm"
      data-proof-beyond-screen
    >
      {space} reaches beyond this screen ({spaceLabel(screenSpace(wideGamut.current))}). The warning
      still marks colors {space} cannot hold.
    </p>
  {/if}
</div>
