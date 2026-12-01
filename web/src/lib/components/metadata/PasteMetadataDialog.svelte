<script lang="ts">
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import { locationName } from '#lib/geotag/placeLabel.ts';
  import {
    METADATA_FIELDS,
    metadataClipboard,
    type MetadataField
  } from '#lib/stores/metadataClipboard.svelte.ts';
  import { places } from '#lib/stores/places.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button } from '@immich/ui';

  const LABELS: Record<MetadataField, string> = {
    description: 'Description',
    location: 'Location',
    tags: 'Tags',
    rating: 'Rating'
  };

  const clipboard = metadataClipboard;

  const values = $derived(
    METADATA_FIELDS.flatMap((field) => {
      const value = valueOf(field);
      return value === null ? [] : [{ field, value }];
    })
  );

  function valueOf(field: MetadataField): string | null {
    const copied = clipboard.copied;
    if (!copied) return null;
    if (field === 'description') return copied.description || null;
    if (field === 'location')
      return copied.location ? locationName(copied.location, places.saved) : null;
    if (field === 'tags') return copied.tags.map((tag) => tag.name).join(', ') || null;
    return copied.rating ? '★'.repeat(copied.rating) : null;
  }
</script>

{#if clipboard.pasting && clipboard.copied}
  <Dialog
    title="Paste metadata"
    subtitle={countOf(clipboard.pasting.length, 'photo')}
    onClose={clipboard.close}
    bodyClass="flex flex-col gap-3"
  >
    <p class="truncate text-caption text-dark/65 touch:text-sm">From {clipboard.copied.name}</p>
    {#if values.length === 0}
      <p class="text-caption text-dark/80 touch:text-sm">It has no metadata to paste.</p>
    {/if}
    <div class="flex flex-col" role="group" aria-label="Fields to paste">
      {#each values as { field, value } (field)}
        <CheckboxRow
          checked={clipboard.fields.includes(field)}
          label={LABELS[field]}
          onChange={(on) => clipboard.toggle(field, on)}
        >
          {#snippet trailing()}
            <span class="ms-auto min-w-0 truncate ps-4 text-xs text-dark/65 touch:text-sm">
              {value}
            </span>
          {/snippet}
        </CheckboxRow>
      {/each}
    </div>
    {#snippet footer()}
      <div class="flex w-full items-center justify-end gap-2">
        <Button
          variant="ghost"
          color="secondary"
          class="touch:hidden"
          disabled={clipboard.busy}
          onclick={clipboard.close}
        >
          Cancel
        </Button>
        <Button
          class="touch:h-12 touch:flex-1 touch:rounded-full"
          loading={clipboard.busy}
          disabled={!values.some(({ field }) => clipboard.fields.includes(field))}
          onclick={clipboard.paste}
        >
          Paste
        </Button>
      </div>
    {/snippet}
  </Dialog>
{/if}
