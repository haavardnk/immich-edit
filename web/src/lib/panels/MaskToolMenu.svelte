<script lang="ts">
  import MaskToolPicker from '#lib/components/editor/MaskToolPicker.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { maskModels } from '#lib/stores/maskModels.svelte.ts';
  import { photoFaces } from '#lib/stores/photoFaces.svelte.ts';
  import { loadPeople } from './maskPanel.svelte';
  import { modeVerb, runPick, type MaskTarget } from './maskTools';
  import type { ToolPick } from './maskToolCatalog';
  import type { Snippet } from 'svelte';

  let {
    open,
    align,
    target,
    heading = false,
    onOpenChange,
    trigger
  }: {
    open: boolean;
    align: 'start' | 'end';
    target: MaskTarget;
    heading?: boolean;
    onOpenChange: (open: boolean) => void;
    trigger: Snippet<[Record<string, unknown>]>;
  } = $props();

  $effect(() => {
    if (open) loadPeople();
  });

  function pick(choice: ToolPick): void {
    onOpenChange(false);
    runPick(target, choice);
  }
</script>

<Popover {open} {align} {onOpenChange} {trigger}>
  {#if heading}
    <div class="section-label px-3 pt-2 text-dark/65 border-b border-hairline pb-2">
      {modeVerb(target.mode)} with
    </div>
  {/if}
  <MaskToolPicker
    aiKinds={maskModels.kinds}
    sceneGroups={maskModels.sceneGroups}
    peopleMasks={maskModels.peopleMasks}
    parts={maskModels.personParts}
    offerParts={maskModels.partsOffered}
    assetId={editor.assetId}
    faces={photoFaces.of(editor.assetId) ?? []}
    aiUnavailable={maskModels.unavailable}
    busy={editor.maskGenerating}
    onpick={pick}
    ondismiss={() => onOpenChange(false)}
  />
</Popover>
