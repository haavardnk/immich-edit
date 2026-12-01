<script lang="ts">
  import { setDescription } from '#lib/browse/assetMeta.ts';
  import { infoSource } from '#lib/browse/info/infoSource.ts';
  import { keyHeld } from '#lib/input/modifiers.svelte.ts';
  import { allows } from '#lib/browse/capabilities.ts';
  import InfoSection from '#lib/components/browse/info/InfoSection.svelte';
  import type { AssetSummary } from '#lib/types/album.ts';
  import TextArea from '#lib/components/TextArea.svelte';
  import { untrack } from 'svelte';

  type Draft = { id: string; text: string };

  const source = infoSource();
  let { asset }: { asset: AssetSummary } = $props();

  const saved = $derived(asset.exifInfo?.description ?? '');
  const writable = $derived(allows(asset, 'metadata'));

  let edit = $state<Draft | null>(null);
  let sent: Draft | null = null;
  let field = $state<HTMLTextAreaElement | null>(null);

  const draft = $derived(edit?.id === asset.id ? edit.text : saved);

  async function commit(pending: Draft | null): Promise<void> {
    if (!pending || pending === sent) return;
    sent = pending;
    const target = source.target(pending.id);
    if (target) await setDescription(target, pending.text.trim());
    if (edit === pending) edit = null;
  }

  $effect(() => {
    const id = asset.id;
    return () => {
      untrack(() => {
        if (edit?.id === id) void commit(edit);
      });
    };
  });

  function oninput(event: Event & { currentTarget: HTMLTextAreaElement }): void {
    edit = { id: asset.id, text: event.currentTarget.value };
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Enter' && !keyHeld('lineBreak', event) && !event.isComposing) {
      event.preventDefault();
      field?.blur();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      edit = null;
      field?.blur();
    }
  }
</script>

{#if writable || saved !== ''}
  <InfoSection title="Description">
    {#if writable}
      <TextArea
        bind:ref={field}
        value={draft}
        size="small"
        rows={2}
        grow
        aria-label="Description"
        placeholder="Add a description"
        class="max-h-40 text-label touch:text-body"
        {oninput}
        onblur={() => void commit(edit)}
        {onkeydown}
      />
    {:else}
      <p class="text-label whitespace-pre-line text-light-950/90 touch:text-body">{saved}</p>
    {/if}
  </InfoSection>
{/if}
