<script lang="ts">
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import ImportThumb from '#lib/components/import/ImportThumb.svelte';
  import { StripView } from '#lib/browse/stripView.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';

  let { scan }: { scan: CardScan } = $props();

  const height = $derived(layout.mode === 'touch' ? 64 : 48);

  const strip = new StripView({
    items: () => importView.items,
    shape: (item) => item.shape,
    height: () => height,
    currentId: () => importView.current?.id ?? null
  });
</script>

<div {@attach strip.attach} class="no-callout shrink-0 overflow-x-auto pb-2 scrollbar-hidden">
  <div class="relative" style:width="{strip.layout.width}px" style:height="{height}px">
    <div class="absolute top-0 flex gap-1" style:left="{strip.offset}px">
      {#each strip.shown as { item, width } (item.id)}
        {@const current = item.id === importView.current?.id}
        <ElementTooltip text={item.name}>
          {#snippet child({ props })}
            <button
              {...props}
              type="button"
              aria-label={item.name}
              aria-current={current || undefined}
              class="relative flex-none overflow-hidden rounded-sm border-2 bg-light-100 outline-none transition-colors duration-fast focus-visible:ring-2 focus-visible:ring-primary {current
                ? 'border-primary'
                : 'border-transparent hover:border-light-950/25'}"
              style:width="{width}px"
              style:height="{height}px"
              onclick={() => (importView.activeId = item.id)}
            >
              <ImportThumb {item} checked={scan.selection.has(item.id)} />
            </button>
          {/snippet}
        </ElementTooltip>
      {/each}
    </div>
  </div>
</div>
