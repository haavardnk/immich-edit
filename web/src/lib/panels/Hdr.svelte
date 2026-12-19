<script lang="ts">
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import ParamSlider from '#lib/components/editor/controls/ParamSlider.svelte';
  import SectionHeader from '#lib/components/editor/controls/SectionHeader.svelte';
  import { commitSectionReset } from '#lib/components/editor/controls/paramReset.ts';
  import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';
  import { fileHdr } from '#lib/editor/fileHdr.svelte.ts';
  import { fileHdrCaption } from '#lib/editor/hdrCaption.ts';
  import { editsToManifest } from '#lib/edits/manifest.ts';
  import { HDR, hdrHeadroom } from '#lib/editor/params/hdr.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';

  const enabled = $derived(editor.hdr.enabled);
  const modified = $derived('hdr' in editsToManifest(editor.edits).ops);
  const viewer = $derived(!hdrDisplay.screen ? 'screen' : !hdrDisplay.browser ? 'browser' : null);
  const fileCaption = $derived(fileHdrCaption(fileHdr.current, enabled));
  const flat = $derived(!editor.isRaw && !fileHdr.current);

  function onRange(checked: boolean): void {
    if (checked !== ui.hdrRange) editor.toggleHdrRange();
  }

  function onToggle(checked: boolean): void {
    if (checked === (fileHdr.current !== null)) delete editor.edits.hdr.enabled;
    else editor.edits.hdr.enabled = checked;
    void editor.onCommit('HDR');
  }
</script>

<div class="flex flex-col gap-1 pb-1" data-hdr-section>
  <SectionHeader title="HDR" section="hdr" {modified} onReset={() => commitSectionReset(HDR)} />
  <CheckboxRow label="Enable HDR" checked={enabled} onChange={onToggle} data-hdr-toggle />
  {#if fileCaption}
    <div transition:reveal>
      {#key fileCaption}
        <p
          in:appear
          class="ps-5 text-caption leading-snug text-dark/65 touch:ps-7.5 touch:text-sm"
          data-hdr-file={fileHdr.current?.kind}
        >
          {fileCaption}
        </p>
      {/key}
    </div>
  {/if}
  {#if enabled}
    <div transition:reveal class="flex flex-col gap-1">
      {#if viewer}
        <p
          class="ps-5 text-caption leading-snug text-dark/65 touch:ps-7.5 touch:text-sm"
          data-hdr-sdr={viewer}
        >
          This {viewer} shows SDR, so the preview does too. Exports keep the HDR.
        </p>
      {/if}
      {#if flat}
        <p
          class="ps-5 text-caption leading-snug text-dark/65 touch:ps-7.5 touch:text-sm"
          data-hdr-flat
        >
          This file holds no light above white. HDR lifts only what
          <span class="text-dark">Exposure</span> pushes past it.
        </p>
      {/if}
      <ParamSlider param={hdrHeadroom} />
      <CheckboxRow
        label="Show HDR range"
        checked={ui.hdrRange}
        onChange={onRange}
        data-hdr-range-toggle
      />
    </div>
  {/if}
</div>
