<script lang="ts">
  import FilenameTemplateField from '#lib/components/FilenameTemplateField.svelte';
  import ImportDestination from '#lib/components/import/ImportDestination.svelte';
  import ImportPresetMenu from '#lib/components/import/ImportPresetMenu.svelte';
  import PillSelect from '#lib/components/PillSelect.svelte';
  import ApplyOptions from '#lib/components/preset/ApplyOptions.svelte';
  import SearchableSelect from '#lib/components/SearchableSelect.svelte';
  import TextInput from '#lib/components/TextInput.svelte';
  import { isManagedTag, toTagRef } from '#lib/browse/managedTags.ts';
  import { IMPORT_NAMES } from '#lib/editor/filenameTemplate.ts';
  import { LOOK_AMOUNT_FULL } from '#lib/edits/lookAmount.ts';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import { extensionOf, type ImportItem } from '#lib/import/shots.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { library } from '#lib/stores/library.svelte.ts';
  import { presets } from '#lib/stores/presets.svelte.ts';
  import { toasts } from '#lib/stores/toasts.svelte.ts';
  import { Field, Select } from '@immich/ui';
  import { onMount } from 'svelte';
  import type { Pairs } from '#lib/api/imports.ts';

  let { example }: { example: ImportItem | null } = $props();

  const id = $props.id();
  const CREDIT_CHARS = 200;
  const PAIRS: { value: Pairs; label: string }[] = [
    { value: 'stack', label: 'Stack' },
    { value: 'separate', label: 'Keep separate' },
    { value: 'raw', label: 'RAW only' },
    { value: 'jpeg', label: 'JPEG only' }
  ];

  const form = $derived(importOptions.form);
  const tags = $derived(library.tags.filter((tag) => !isManagedTag(toTagRef(tag))));
  const names = $derived(
    example
      ? {
          original: example.name.replace(/\.[^.]+$/, ''),
          date: example.taken.slice(0, 10),
          position: 1,
          total: 1
        }
      : null
  );

  onMount(() => {
    Promise.all([
      library.ensure('albums'),
      library.ensure('tags'),
      presets.loaded || presets.load()
    ])
      .then(importOptions.dropMissing)
      .catch((e: unknown) => toasts.fail('Could not load albums and tags', e));
  });

  async function newAlbum(name: string): Promise<void> {
    const album = await library.createAlbum(name);
    if (album) importOptions.set({ album_ids: [...form.album_ids, album.id] });
  }

  function pickLook([id]: string[]): void {
    const preset = id ? { id, amount: form.preset?.amount ?? LOOK_AMOUNT_FULL } : null;
    importOptions.set({ preset });
  }
</script>

<section class="flex flex-col gap-1.5" aria-labelledby="import-preset">
  <h2 id="import-preset" class="section-label text-dark/65">Import preset</h2>
  <ImportPresetMenu />
</section>
<ImportDestination />
<section class="flex flex-col gap-1" aria-labelledby="import-add">
  <h2 id="import-add" class="section-label mb-0.5 text-dark/65">Add to photos</h2>
  <PillSelect
    label="Albums"
    placeholder="Add album…"
    options={library.albums}
    bind:selected={() => form.album_ids, (album_ids) => importOptions.set({ album_ids })}
    getLabel={(album) => album.albumName}
    onCreate={newAlbum}
  />
  <PillSelect
    label="Tags"
    placeholder="Add tag…"
    options={tags}
    bind:selected={() => form.tag_ids, (tag_ids) => importOptions.set({ tag_ids })}
    getLabel={(tag) => tag.value || tag.name}
  />
  <div class="panel-row min-h-7 items-start">
    <span class="editor-compact-label flex h-7 items-center select-none">Preset</span>
    <div class="col-span-2 col-start-2 min-w-0">
      <SearchableSelect
        compact
        color="neutral"
        multiple={false}
        options={presets.presets}
        bind:selected={() => (form.preset ? [form.preset.id] : []), pickLook}
        getId={(preset) => preset.id}
        getLabel={(preset) => preset.name}
        placeholder="None"
        label="Preset"
      />
    </div>
  </div>
  {#if form.preset}
    {@const preset = form.preset}
    <div transition:reveal>
      <ApplyOptions
        amount={preset.amount}
        onamount={(amount) => importOptions.set({ preset: { ...preset, amount } })}
      />
    </div>
  {/if}
</section>
<section class="flex flex-col gap-1" aria-labelledby="import-files">
  <h2 id="import-files" class="section-label mb-0.5 text-dark/65">Files</h2>
  <Field label="RAW + JPEG" size="tiny">
    <Select
      size="tiny"
      class="editor-compact-select editor-compact-field"
      options={PAIRS}
      value={form.pairs}
      onChange={(pairs) => importOptions.set({ pairs })}
    />
  </Field>
  <FilenameTemplateField
    rules={IMPORT_NAMES}
    example={names}
    extension={example ? extensionOf(example.name).toUpperCase() : 'JPG'}
    bind:value={
      () => form.filename_template ?? '',
      (value) => importOptions.set({ filename_template: value || null })
    }
  />
  <TextInput
    label="Creator"
    compact
    color="neutral"
    maxlength={CREDIT_CHARS}
    aria-describedby="{id}-credit"
    bind:value={() => form.creator ?? '', (value) => importOptions.set({ creator: value || null })}
  />
  <TextInput
    label="Copyright"
    compact
    color="neutral"
    maxlength={CREDIT_CHARS}
    aria-describedby="{id}-credit"
    bind:value={
      () => form.copyright ?? '', (value) => importOptions.set({ copyright: value || null })
    }
  />
  <p id="{id}-credit" class="text-xs text-dark/65">
    Written into exports. The photo itself is not changed. What the camera set is kept.
  </p>
</section>
