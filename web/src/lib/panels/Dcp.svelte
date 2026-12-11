<script lang="ts">
  import SegmentedChoice from '#lib/components/settings/SegmentedChoice.svelte';
  import RevealContent from '#lib/components/RevealContent.svelte';
  import DcpPicker from './dcp/DcpPicker.svelte';
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import DeleteConfirmation from '#lib/components/DeleteConfirmation.svelte';
  import FileImportButton from '#lib/components/FileImportButton.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import { mdiChevronDown, mdiClose, mdiTuneVariant } from '@mdi/js';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { session } from '#lib/stores/session.svelte.ts';
  import { importDcp, deleteDcp } from '#lib/api/dcp.ts';
  import { ApiError } from '#lib/api/client.ts';
  import { toasts } from '#lib/stores/toasts.svelte.ts';
  import type { DcpIlluminant, DcpMode } from '#lib/types/edits.ts';
  import { Button, Icon, IconButton } from '@immich/ui';
  import { Collapsible } from 'bits-ui';
  import CollapsibleTrigger from '#lib/components/CollapsibleTrigger.svelte';
  import { reveal } from '#lib/motion/reveal.ts';

  let optionsOpen = $state(false);
  let pendingDelete = $state(false);

  const profiles = editor.cameraProfiles;
  const dcps = $derived(profiles.list);
  const loaded = $derived(profiles.loaded);
  const autoMatch = $derived(profiles.autoMatch);

  const dcp = $derived(editor.edits.color.dcp);
  const selectedId = $derived(dcp.mode === 'profile' ? dcp.profile_id : null);
  const selected = $derived(dcps.find((profile) => profile.id === selectedId) ?? null);
  const missingSelected = $derived(loaded && !!selectedId && !selected);
  const replacement = $derived.by(() => {
    const id = selected?.retired ? selected.replacement : null;
    return id ? (dcps.find((profile) => profile.id === id) ?? null) : null;
  });
  const cameraModel = $derived(editor.asset?.exifInfo?.model ?? null);

  const illuminants: { value: DcpIlluminant; label: string }[] = [
    { value: 'interpolated', label: 'Auto' },
    { value: 'first', label: 'Illum 1' },
    { value: 'second', label: 'Illum 2' }
  ];

  $effect(() => {
    void profiles.ensureList();
  });

  $effect(() => {
    void profiles.ensureMatch();
  });

  function select(mode: DcpMode, id: string | null): void {
    dcp.mode = mode;
    dcp.profile_id = id;
    pendingDelete = false;
    const action =
      mode === 'auto'
        ? 'DCP Auto Match'
        : mode === 'off'
          ? 'Default Color'
          : mode === 'flat'
            ? 'Flat Profile'
            : 'Select DCP Profile';
    void editor.onCommit(action);
  }

  function setIlluminant(value: DcpIlluminant): void {
    dcp.illuminant = value;
    void editor.onCommit('DCP Illuminant');
  }

  function toggle(
    field: 'use_tone_curve' | 'use_base_table' | 'use_look_table' | 'use_baseline_exposure',
    label: string,
    checked: boolean
  ): void {
    dcp[field] = checked;
    void editor.onCommit(label);
  }

  async function importFile(file: File): Promise<void> {
    const name = file.name.replace(/\.[^.]+$/, '');
    const bytes = new Uint8Array(await file.arrayBuffer());
    try {
      const meta = await importDcp(name, bytes);
      await profiles.reload();
      select('profile', meta.id);
    } catch (err) {
      if (err instanceof ApiError && err.status === 409) {
        const existing = err.message.split(':').pop()?.trim();
        await profiles.reload();
        const duplicate = dcps.find((profile) => profile.id === existing);
        if (duplicate) {
          select(duplicate.bundled ? 'auto' : 'profile', duplicate.bundled ? null : duplicate.id);
          toasts.push(
            'info',
            duplicate.bundled
              ? 'Profile is already included in Auto match.'
              : 'Profile already imported — selected existing.'
          );
        }
      } else if (err instanceof ApiError && err.status === 400) {
        toasts.push('error', `Invalid profile: ${err.message}`);
      } else {
        toasts.push('error', 'Profile import failed.');
      }
    }
  }

  async function confirmDelete(): Promise<void> {
    if (!selected || selected.bundled) return;
    try {
      await deleteDcp(selected.id);
      select('auto', null);
      await profiles.reload();
    } catch {
      toasts.push('error', 'Profile delete failed.');
    }
  }
</script>

<div class="flex flex-col gap-1 pb-1">
  <div class="flex items-center gap-1">
    <div class="min-w-0 flex-1">
      <DcpPicker
        profiles={dcps}
        mode={dcp.mode}
        {selectedId}
        {autoMatch}
        {cameraModel}
        onSelect={select}
      />
    </div>
    {#if selected && !selected.bundled && session.isAdmin}
      <DeleteConfirmation
        bind:pending={pendingDelete}
        label="Delete imported profile"
        confirmLabel="Confirm delete profile"
        onconfirm={confirmDelete}
      />
    {/if}
  </div>

  {#if session.isAdmin}
    <FileImportButton accept=".dcp" label="Import .dcp profile" fullWidth onfile={importFile} />
  {/if}

  {#if missingSelected}
    <div transition:reveal>
      <Notice color="warning" message="Referenced profile is unavailable" class="mx-1">
        <IconButton
          size="tiny"
          variant="ghost"
          color="secondary"
          icon={mdiClose}
          title="Return to auto match"
          aria-label="Return to auto match"
          onclick={() => select('auto', null)}
        />
      </Notice>
    </div>
  {/if}

  {#if selected?.retired}
    <div transition:reveal data-dcp-retired>
      <Notice
        color="info"
        message={replacement
          ? 'Retired profile. A newer one for this camera is available.'
          : 'Retired profile. No longer bundled, still applied.'}
        class="mx-1"
      >
        {#if replacement}
          {@const next = replacement}
          <Button
            type="button"
            size="tiny"
            variant="ghost"
            color="secondary"
            class="shrink-0"
            onclick={() => select('profile', next.id)}
          >
            Use newer
          </Button>
        {/if}
      </Notice>
    </div>
  {/if}

  {#if dcp.mode !== 'off' && dcp.mode !== 'flat'}
    <Collapsible.Root bind:open={optionsOpen} class="flex flex-col gap-1">
      <CollapsibleTrigger
        class="flex h-7 items-center gap-1.5 rounded-md px-2 text-caption font-medium text-dark/65 transition-colors hover:bg-ghost hover:text-dark"
      >
        <Icon icon={mdiTuneVariant} size="14px" aria-hidden="true" />
        <span class="flex-1 text-left">Profile options</span>
        <Icon
          icon={mdiChevronDown}
          size="14px"
          class="transition-transform {optionsOpen ? 'rotate-180' : ''}"
          aria-hidden="true"
        />
      </CollapsibleTrigger>

      <RevealContent class="flex flex-col gap-1 border-t border-hairline pt-1">
        <div class="flex flex-col gap-1">
          <span class="text-micro font-medium text-dark/65">Illuminant</span>
          <SegmentedChoice
            label="Illuminant"
            fill
            value={dcp.illuminant}
            options={illuminants}
            onChange={setIlluminant}
          />
        </div>

        <div class="flex flex-col gap-0.5">
          <CheckboxRow
            label="Base table (HueSatMap)"
            checked={dcp.use_base_table}
            onChange={(v) => toggle('use_base_table', 'DCP Base Table', v)}
          />
          <CheckboxRow
            label="Tone curve"
            checked={dcp.use_tone_curve}
            onChange={(v) => toggle('use_tone_curve', 'DCP Tone Curve', v)}
          />
          <CheckboxRow
            label="Look table"
            checked={dcp.use_look_table}
            onChange={(v) => toggle('use_look_table', 'DCP Look Table', v)}
          />
          <CheckboxRow
            label="Baseline exposure"
            checked={dcp.use_baseline_exposure}
            onChange={(v) => toggle('use_baseline_exposure', 'DCP Baseline Exposure', v)}
          />
        </div>
      </RevealContent>
    </Collapsible.Root>
  {/if}
</div>
