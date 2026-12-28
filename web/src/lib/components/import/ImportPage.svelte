<script lang="ts">
  import ImportBar from '#lib/components/import/ImportBar.svelte';
  import ImportFooter from '#lib/components/import/ImportFooter.svelte';
  import ImportOptions from '#lib/components/import/ImportOptions.svelte';
  import ImportViews from '#lib/components/import/ImportViews.svelte';
  import TouchImport from '#lib/components/import/touch/TouchImport.svelte';
  import ImportStage from '#lib/components/import/ImportStage.svelte';
  import ImportRunPanel from '#lib/components/import/ImportRunPanel.svelte';
  import ImportSource from '#lib/components/import/ImportSource.svelte';
  import ImportStart from '#lib/components/import/ImportStart.svelte';
  import PanelResize from '#lib/components/shell/PanelResize.svelte';
  import { groupDays } from '#lib/browse/dayGroups.ts';
  import { cardFromDrop } from '#lib/import/card.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import { optionsPanel, sourcePanel } from '#lib/import/panels.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { FileDrop } from '#lib/utils/fileDrop.svelte.ts';
  import { onMount, untrack } from 'svelte';

  const drop = new FileDrop((data) => {
    importView.reset();
    void importModule.open(cardFromDrop(data));
  });

  const scan = $derived(importModule.scan);
  const run = $derived(importModule.run);
  const items = $derived(scan?.shown ?? run?.items ?? []);
  const days = $derived(groupDays(items));
  const sides = $derived(layout.wide ? [] : [sourcePanel]);
  const columns = $derived(
    [
      ...sides.map(({ bounds, width }) => `minmax(${bounds.min}px, ${width}px)`),
      'minmax(20rem, 1fr)',
      `minmax(${optionsPanel.bounds.min}px, ${optionsPanel.width}px)`
    ].join(' ')
  );

  $effect(() => {
    const { pairs } = importOptions.form;
    const current = scan;
    untrack(() => current?.usePairs(pairs));
  });

  onMount(() => {
    importModule.show();
    void importOptions.load();
    return () => {
      importModule.hide();
      importView.reset();
    };
  });
</script>

<div
  {@attach drop.attach}
  class="app-frame relative flex h-(--app-height) flex-col bg-light"
  data-testid="import-page"
>
  {#if layout.compact}
    <TouchImport {items} {days} />
  {:else}
    <ImportBar {days} />
    {#if !scan && !run}
      <main class="min-h-0 flex-1"><ImportStart over={drop.over} /></main>
    {:else}
      <div class="grid min-h-0 flex-1" style:grid-template-columns={columns}>
        {#if scan && !layout.wide}
          <ImportSource name={scan.name} total={scan.total} size={scan.size} {days} {scan} />
        {:else if run && !layout.wide}
          <ImportSource name={run.record.name} total={run.total} size={run.record.size} {days} />
        {/if}
        <main class="flex min-h-0 min-w-0 flex-col">
          {#if layout.wide && scan && !importView.previewing}
            <div class="px-3 py-2"><ImportViews {scan} fill /></div>
          {/if}
          <ImportStage {items} {scan} {run} />
        </main>
        <aside
          aria-label="Import options"
          class="relative flex min-h-0 flex-col border-l border-hairline bg-light-50"
        >
          <PanelResize panel={optionsPanel} label="Resize import options" side="left" />
          {#if scan}
            <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-3 py-3">
              <ImportOptions example={items[0] ?? null} />
            </div>
            <ImportFooter {scan} />
          {:else if run}
            <ImportRunPanel {run} />
          {/if}
        </aside>
      </div>
    {/if}
  {/if}
  {#if drop.over && (scan || run)}
    <div
      transition:appear
      class="pointer-events-none absolute inset-2 z-20 flex items-center justify-center rounded-xl border-2 border-dashed border-primary bg-light/80 text-body font-semibold text-light-950"
    >
      Drop to import
    </div>
  {/if}
</div>
