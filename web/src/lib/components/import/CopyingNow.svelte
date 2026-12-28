<script lang="ts">
  import ImportTile from '#lib/components/import/ImportTile.svelte';
  import type { ImportRun } from '#lib/import/run.svelte.ts';
  import { reorder, reveal } from '#lib/motion/reveal.ts';

  let { run }: { run: ImportRun } = $props();

  const now = $derived(
    run.items.flatMap((item) => {
      const progress = run.progress.get(item.id);
      return progress?.state === 'copying' ? [{ item, progress }] : [];
    })
  );
</script>

{#if now.length > 0}
  <section aria-labelledby="copying-now" transition:reveal>
    <h2 id="copying-now" class="section-label mb-1.5 text-dark/65">Copying now</h2>
    <div class="grid grid-cols-3 gap-1">
      {#each now as { item, progress } (item.id)}
        <div animate:reorder in:reveal class="aspect-3/2">
          <ImportTile {item} {progress} />
        </div>
      {/each}
    </div>
  </section>
{/if}
