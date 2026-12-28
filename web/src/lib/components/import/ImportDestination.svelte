<script lang="ts">
  import type { Organize } from '#lib/api/imports.ts';
  import DestinationSetup from '#lib/components/import/DestinationSetup.svelte';
  import DestinationTree from '#lib/components/import/DestinationTree.svelte';
  import FolderPicker from '#lib/components/import/FolderPicker.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import SegmentedChoice from '#lib/components/settings/SegmentedChoice.svelte';
  import TextInput from '#lib/components/TextInput.svelte';
  import {
    DATE_FOLDERS,
    dateFolderText,
    importDestination
  } from '#lib/import/destination.svelte.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { importOptions } from '#lib/import/options.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { Field, Select } from '@immich/ui';

  const PLACES = [
    { value: 'immich', label: 'Immich' },
    { value: 'library', label: 'External library' }
  ] as const;
  const ORGANIZE: { value: Organize; label: string }[] = [
    { value: 'date', label: 'By date' },
    { value: 'card', label: 'Same folders' },
    { value: 'flat', label: 'One folder' }
  ];
  const CUSTOM = 'custom';
  const PATTERN_CHARS = 100;

  let writing = $state(false);

  const destination = $derived(importOptions.form.destination);
  const { choice, choices, list, busy } = $derived(importDestination);
  const example = $derived(
    importModule.scan?.shown[0]?.taken.slice(0, 10) ?? new Date().toISOString().slice(0, 10)
  );
  const custom = $derived(
    writing || (destination !== null && !DATE_FOLDERS.includes(destination.date_folders))
  );
  const patterns = $derived([
    ...DATE_FOLDERS.map((value) => ({ value, label: dateFolderText(value, example) })),
    { value: CUSTOM, label: 'Custom…' }
  ]);

  function pickPattern(pattern: string): void {
    writing = pattern === CUSTOM;
    if (!writing) importDestination.set({ date_folders: pattern });
  }
</script>

<section class="flex flex-col gap-1.5" aria-labelledby="import-destination">
  <h2 id="import-destination" class="section-label text-dark/65">Destination</h2>
  <SegmentedChoice
    options={PLACES}
    value={importOptions.toLibrary ? 'library' : 'immich'}
    label="Destination"
    appearance="view"
    fill
    onChange={(place) => importDestination.use(place === 'library')}
  />
  {#if importOptions.toLibrary}
    <div transition:reveal class="flex flex-col gap-1">
      {#if importDestination.failure}
        <Notice message={importDestination.failure} />
      {/if}
      {#if choices.length > 0}
        <div in:appear class="flex flex-col gap-1">
          <Field label="Library" size="tiny">
            <Select
              size="tiny"
              class="editor-compact-select editor-compact-field"
              placeholder="Choose"
              options={choices.map(({ id, name }) => ({ value: id, label: name }))}
              value={choice?.id}
              onChange={(id) => {
                const picked = choices.find((candidate) => candidate.id === id);
                if (picked) importDestination.choose(picked);
              }}
            />
          </Field>
          {#if destination && choice}
            <div transition:reveal class="flex flex-col gap-1">
              <FolderPicker {choice} folder={destination.folder} />
              <Field label="Organize" size="tiny">
                <Select
                  size="tiny"
                  class="editor-compact-select editor-compact-field"
                  options={ORGANIZE}
                  value={destination.organize}
                  onChange={(organize) => importDestination.set({ organize })}
                />
              </Field>
              {#if destination.organize === 'date'}
                <div transition:reveal class="flex flex-col gap-1">
                  <Field label="Date folders" size="tiny">
                    <Select
                      size="tiny"
                      class="editor-compact-select editor-compact-field"
                      options={patterns}
                      value={custom ? CUSTOM : destination.date_folders}
                      onChange={pickPattern}
                    />
                  </Field>
                  {#if custom}
                    <div transition:reveal>
                      <TextInput
                        label="Pattern"
                        compact
                        color="neutral"
                        maxlength={PATTERN_CHARS}
                        aria-describedby="import-date-pattern"
                        bind:value={
                          () => destination.date_folders,
                          (date_folders) => importDestination.set({ date_folders })
                        }
                      />
                      <p id="import-date-pattern" class="mt-1 text-xs text-dark/65">
                        Use {'{yyyy}'}, {'{mm}'} and {'{dd}'}, with / between folders.
                      </p>
                    </div>
                  {/if}
                </div>
              {/if}
              <DestinationTree root={choice.name} folder={destination.folder} />
            </div>
          {/if}
        </div>
      {:else if list}
        <div in:appear><DestinationSetup /></div>
      {:else if busy}
        <p in:appear class="text-caption text-dark/65" role="status">Checking your libraries…</p>
      {/if}
    </div>
  {/if}
</section>
