<script lang="ts">
  import type { ExportPreset } from '#lib/api/exportPresets.ts';
  import { Badge, Button } from '@immich/ui';
  import { mdiCheck, mdiRestore } from '@mdi/js';
  import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';
  import type { ReplaceTarget } from '#lib/panels/export/presetExporter.ts';
  import { replaceToSave } from '#lib/panels/export/presetState.ts';

  let {
    preset,
    target,
    replaceAllowed,
    onsettled
  }: {
    preset: ExportPreset;
    target: ReplaceTarget;
    replaceAllowed: boolean;
    onsettled: () => void;
  } = $props();

  let saving = $state(false);

  async function update(): Promise<void> {
    if (saving) return;
    saving = true;
    const replaceOriginal = replaceToSave(preset, target.replaceOriginal, replaceAllowed);
    try {
      if (await exportPresets.update(preset, replaceOriginal)) onsettled();
    } finally {
      saving = false;
    }
  }

  function revert(): void {
    exportPresets.apply(preset, target);
    onsettled();
  }
</script>

<div
  role="group"
  aria-label="Changes to {preset.name}"
  class="mx-2 my-1.5 flex flex-wrap items-center gap-x-2.5 gap-y-2 rounded-lg bg-light-200 py-1.5 ps-3 pe-1.5 touch:mx-3 touch:gap-y-2.5 touch:p-3"
>
  <div class="flex min-w-0 flex-1 items-center gap-2 touch:min-w-40">
    <Badge size="tiny" color="secondary" class="shrink-0">Edited</Badge>
    <span class="truncate text-xs text-dark touch:text-body">{preset.name}</span>
  </div>
  <div class="flex shrink-0 items-center gap-1 touch:grow touch:justify-end touch:gap-2">
    <Button
      size="tiny"
      variant="ghost"
      color="secondary"
      leadingIcon={mdiRestore}
      class="touch:min-h-11 touch:text-sm"
      aria-label="Revert to {preset.name}"
      onclick={revert}
    >
      Revert
    </Button>
    <Button
      size="tiny"
      color="primary"
      leadingIcon={mdiCheck}
      class="touch:min-h-11 touch:flex-1 touch:text-sm"
      loading={saving}
      disabled={saving}
      aria-label="Update preset {preset.name}"
      onclick={() => void update()}
    >
      Update preset
    </Button>
  </div>
</div>
