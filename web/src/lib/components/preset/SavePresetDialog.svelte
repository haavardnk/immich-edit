<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import SearchableSelect from '#lib/components/SearchableSelect.svelte';
  import TextInput from '#lib/components/TextInput.svelte';
  import CopySectionsActions from '#lib/components/editor/CopySectionsActions.svelte';
  import CopySectionsForm from '#lib/components/editor/CopySectionsForm.svelte';
  import type { Preset } from '#lib/api/presets.ts';
  import { DEFAULT_PRESET_SELECTION, PRESET_TOOLS } from '#lib/editor/copyTools.ts';
  import { ToolSelection } from '#lib/editor/toolSelection.svelte.ts';
  import { editsToManifest, manifestToEdits } from '#lib/edits/manifest.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { presets } from '#lib/stores/presets.svelte.ts';
  import type { Edits } from '#lib/types/edits.ts';
  import { Button } from '@immich/ui';

  let { preset, onClose }: { preset?: Preset; onClose: () => void } = $props();

  const initial = untrack(() => preset);
  const tools = new ToolSelection(initial?.tools ?? DEFAULT_PRESET_SELECTION, PRESET_TOOLS);
  tools.offer(
    PRESET_TOOLS,
    initial
      ? manifestToEdits(initial.manifest)
      : ($state.snapshot(untrack(() => editor.edits)) as Edits),
    initial ? null : untrack(() => editor.lastTouchedTool)
  );
  let name = $state(initial?.name ?? '');
  let group = $state<string[]>(initial?.group_name ? [initial.group_name] : []);
  let newGroups = $state<string[]>([]);
  let saving = $state(false);
  let nameInput = $state<HTMLInputElement | null>(null);

  $effect(() => nameInput?.focus());

  const groups = $derived([
    ...new Set([...presets.grouped.map((g) => g.group).filter(Boolean), ...newGroups])
  ]);
  const blocked = $derived(!name.trim() || tools.count === 0 || saving);

  function addGroup(value: string): void {
    newGroups.push(value);
    group = [value];
  }

  async function save(): Promise<void> {
    const trimmed = name.trim();
    if (blocked) return;
    saving = true;
    const input = {
      name: trimmed,
      group_name: group[0] ?? null,
      manifest: initial?.manifest ?? editsToManifest($state.snapshot(editor.edits)),
      tools: $state.snapshot(tools.checked)
    };
    const saved = initial ? await presets.update(initial.id, input) : await presets.create(input);
    saving = false;
    if (saved) onClose();
  }

  function saveOnEnter(event: KeyboardEvent): void {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    void save();
  }
</script>

<Dialog title={initial ? 'Edit preset' : 'Save preset'} size="large" {onClose}>
  {#snippet actions()}
    <CopySectionsActions {tools} />
  {/snippet}

  {#snippet footer()}
    <div class="ms-auto flex gap-2 touch:w-full">
      <Button
        size="tiny"
        variant="ghost"
        color="secondary"
        class="bg-light-100 hover:bg-light-200 touch:h-12 touch:flex-1 touch:rounded-full touch:text-base"
        onclick={onClose}
      >
        Cancel
      </Button>
      <Button
        size="tiny"
        color="primary"
        class="touch:h-12 touch:flex-1 touch:rounded-full touch:text-base"
        disabled={blocked}
        onclick={() => void save()}
      >
        Save
      </Button>
    </div>
  {/snippet}

  <div class="@container flex flex-col gap-3 touch:gap-2">
    <div
      class="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-4 gap-y-2 touch:@min-[640px]:grid-cols-[auto_minmax(0,1fr)_auto_minmax(0,1fr)]"
    >
      <span class="editor-compact-label select-none" aria-hidden="true">Name</span>
      <TextInput
        compact
        color="neutral"
        class="touch:[&_input]:h-11"
        aria-label="Preset name"
        bind:ref={nameInput}
        bind:value={name}
        onkeydown={saveOnEnter}
      />
      <span class="editor-compact-label select-none" aria-hidden="true">Group</span>
      <SearchableSelect
        compact
        color="neutral"
        options={groups}
        bind:selected={group}
        commitOnClose
        getId={(g) => g}
        getLabel={(g) => g}
        multiple={false}
        placeholder="Choose or create…"
        label="Preset group"
        onCreate={addGroup}
      />
    </div>
    <CopySectionsForm {tools} lastTouched={!initial} />
  </div>
</Dialog>
