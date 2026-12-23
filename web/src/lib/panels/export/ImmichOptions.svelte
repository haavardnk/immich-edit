<script lang="ts">
  import SegmentedChoice from '#lib/components/settings/SegmentedChoice.svelte';
  import { library } from '#lib/stores/library.svelte.ts';
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import PillSelect from '#lib/components/PillSelect.svelte';
  import { isManagedTag, toTagRef } from '#lib/browse/managedTags.ts';
  import { reasonFor } from '#lib/browse/capabilities.ts';
  import Notice from '#lib/components/Notice.svelte';
  import { immichCapabilities } from '#lib/stores/immichCapabilities.svelte.ts';
  import { REPLACE_STACKS, replaceWarning } from '#lib/panels/export/replace.ts';
  import type { ExportFormValues } from '#lib/panels/export/settings.ts';
  import type { StackPrimary } from '#lib/api/export.ts';

  let {
    form = $bindable<ExportFormValues>(),
    replaceOriginal = $bindable(false),
    stackable = true,
    stackReason = reasonFor('stack'),
    replaceReason = null,
    externalNote = null
  }: {
    form: ExportFormValues;
    replaceOriginal?: boolean;
    stackable?: boolean;
    stackReason?: string;
    replaceReason?: string | null;
    externalNote?: string | null;
  } = $props();

  const replacing = $derived(replaceOriginal && replaceReason === null);
  const canStack = $derived(stackable && !replacing);

  const availableTags = $derived(library.tags.filter((tag) => !isManagedTag(toTagRef(tag))));
</script>

<div class="flex flex-col gap-1">
  <PillSelect
    label="Albums"
    placeholder="Add album…"
    options={library.albums}
    bind:selected={form.albumIds}
    getLabel={(album) => album.albumName}
  />
  <PillSelect
    label="Tags"
    placeholder="Add tag…"
    options={availableTags}
    bind:selected={form.tagIds}
    getLabel={(tag) => tag.value || tag.name}
  />

  <div class="grid grid-cols-2 gap-x-2 touch:grid-cols-1">
    <CheckboxRow
      label="Mark as favorite"
      checked={form.favorite}
      onChange={(v) => (form.favorite = v)}
    />
    <DisabledReason
      locked={!canStack}
      reason={replacing ? REPLACE_STACKS : stackReason}
      class="w-fit"
    >
      <CheckboxRow
        label="Stack with original"
        checked={canStack && form.stackWithOriginal}
        disabled={!canStack}
        onChange={(v) => (form.stackWithOriginal = v)}
      />
    </DisabledReason>
    <DisabledReason locked={replaceReason !== null} reason={replaceReason ?? ''} class="w-fit">
      <CheckboxRow
        label="Replace original"
        checked={replacing}
        disabled={replaceReason !== null}
        onChange={(v) => (replaceOriginal = v)}
      />
    </DisabledReason>
  </div>

  {#if replacing}
    <Notice
      color="warning"
      message={[
        replaceWarning(immichCapabilities.trashDays),
        ...(externalNote ? [externalNote] : [])
      ]}
    />
  {/if}

  {#if canStack && form.stackWithOriginal}
    <div class="ml-5 self-start">
      <SegmentedChoice
        label="Stack primary"
        value={form.stackPrimary}
        options={[
          { value: 'edited', label: 'Edit primary' },
          { value: 'original', label: 'Original primary' }
        ]}
        onChange={(v) => (form.stackPrimary = v as StackPrimary)}
      />
    </div>
  {/if}
</div>
