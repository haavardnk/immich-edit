<script lang="ts">
  import EarlierExport from '#lib/panels/export/EarlierExport.svelte';
  import ExportForm from '#lib/panels/export/ExportForm.svelte';
  import ExportResult from '#lib/panels/export/ExportResult.svelte';
  import SaveAutomatically from '#lib/panels/export/SaveAutomatically.svelte';
  import type { EditorExporter } from '#lib/panels/export/editorExport.svelte.ts';
  import type { Snippet } from 'svelte';

  let {
    exporter,
    presetMenu = true,
    onWatermarkPick,
    children
  }: {
    exporter: EditorExporter;
    presetMenu?: boolean;
    onWatermarkPick?: () => void;
    children?: Snippet;
  } = $props();
</script>

<ExportForm
  scope={exporter.scope}
  presets={presetMenu ? exporter : undefined}
  crop={exporter.crop}
  hdrPhotos={exporter.hdrPhotos}
  {onWatermarkPick}
  bind:replaceOriginal={exporter.replaceOriginal}
/>
<EarlierExport
  earlier={exporter.earlier}
  query={exporter.earlierQuery}
  replaceReason={exporter.scope.conflictReason}
/>
<ExportResult result={exporter.result} busy={exporter.busy} onRetry={exporter.retry} />
{@render children?.()}
<SaveAutomatically />
