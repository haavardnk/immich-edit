<script lang="ts">
  import CheckboxRow from '#lib/components/CheckboxRow.svelte';
  import ParamSlider from '#lib/components/editor/controls/ParamSlider.svelte';
  import SectionHeader from '#lib/components/editor/controls/SectionHeader.svelte';
  import { commitSectionReset } from '#lib/components/editor/controls/paramReset.ts';
  import Notice from '#lib/components/Notice.svelte';
  import { editsToManifest } from '#lib/edits/manifest.ts';
  import { sectionLabel } from '#lib/editor/params/define.ts';
  import { LENS, lensDistortion, lensVignetting } from '#lib/editor/params/lens.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { enableProfile } from '#lib/stores/editor/lensProfiles.svelte.ts';
  import LensPicker from '#lib/panels/lens/LensPicker.svelte';
  import { reveal } from '#lib/motion/reveal.ts';
  import { Button } from '@immich/ui';

  const profiles = editor.lensProfiles;
  const auto = $derived(profiles.auto);
  const profile = $derived(profiles.active);
  const profileError = $derived(profiles.error);
  const profileLoading = $derived(auto === null && profileError === null);
  const shot = $derived(profile?.focal_length ? profile : auto);
  const shotText = $derived(
    shot?.focal_length
      ? [
          `${shot.focal_length.toFixed(0)}mm`,
          shot.aperture ? `f/${shot.aperture.toFixed(1)}` : null
        ]
          .filter(Boolean)
          .join(' · ')
      : null
  );

  const pickUnfit = $derived(
    editor.edits.lens.profile_lens !== null && profile !== null && !profile.picked
  );
  const hasProfile = $derived(!!profile?.edits);
  const hasCa = $derived(
    !!profile?.edits &&
      (profile.edits.ca_red_scale_x10000 !== 0 || profile.edits.ca_blue_scale_x10000 !== 0)
  );
  const autoOn = $derived(editor.isRaw && !!auto?.edits && !!auto.auto);
  const profileEnabled = $derived(editor.edits.lens.profile_enabled ?? autoOn);
  const correctionsOff = $derived(hasProfile && !profileEnabled);
  const isAuto = $derived(editor.edits.lens.profile_enabled === null && autoOn);
  const modified = $derived('lens_profile' in editsToManifest(editor.edits).ops);

  $effect(() => profiles.syncPick());

  function onToggleProfile(enabled: boolean): void {
    const lens = editor.edits.lens;
    lens.profile_enabled = enabled;
    if (enabled) {
      if (lens.k1 === 0 && lens.k2 === 0 && lens.k3 === 0) profiles.loadActiveCoefficients();
      enableProfile(lens);
    }
    void editor.onCommit('Lens Profile');
  }

  function onToggleCa(enabled: boolean): void {
    editor.edits.lens.ca_enabled = enabled;
    if (
      enabled &&
      editor.edits.lens.ca_red_scale_x10000 === 0 &&
      editor.edits.lens.ca_blue_scale_x10000 === 0
    ) {
      profiles.loadActiveCoefficients();
    }
    void editor.onCommit('Chromatic Aberration');
  }

  function onToggleConstrain(checked: boolean): void {
    if (editor.edits.lens.profile_enabled === null) {
      editor.edits.lens.profile_enabled = autoOn;
      profiles.loadActiveCoefficients();
    }
    editor.edits.lens.constrain_crop = checked;
    void editor.onCommit('Constrain Crop');
  }
</script>

<div class="flex flex-col gap-1">
  <div class="flex flex-col gap-1">
    <SectionHeader
      title="Lens Profile"
      section="lens"
      {modified}
      onReset={() => commitSectionReset(LENS)}
      resetTitle="Reset {sectionLabel(LENS)}"
    />
    {#if profileLoading}
      <div class="text-caption text-dark/65">Loading…</div>
    {:else if profileError}
      <Notice message={profileError}>
        <Button size="tiny" variant="ghost" color="secondary" onclick={profiles.retry}>
          Try again
        </Button>
      </Notice>
    {:else}
      <LensPicker
        choices={profiles.choices}
        selected={editor.edits.lens.profile_lens}
        autoMatch={auto}
        reportedLens={editor.asset?.exifInfo?.lensModel ?? null}
        off={correctionsOff}
        onOpen={() => profiles.loadChoices()}
        onSelect={(name) => void profiles.pick(name)}
      />
      {#if pickUnfit}
        <div transition:reveal class="text-caption leading-tight text-dark/65" data-lens-unfit>
          Not available for this camera · using Auto match
        </div>
      {/if}
      {#if shotText || correctionsOff}
        <div transition:reveal class="text-caption leading-tight text-dark/65">
          {#if shotText}<span data-lens-shot>{shotText}</span>{/if}{#if correctionsOff}<span
              transition:reveal={{ axis: 'x' }}
              class="inline-block align-bottom whitespace-nowrap"
              data-lens-off
            >
              {shotText ? '\u00a0· ' : ''}Corrections off
            </span>{/if}
        </div>
      {/if}
    {/if}
  </div>

  <CheckboxRow
    label="Enable Profile Corrections"
    checked={profileEnabled}
    disabled={!hasProfile}
    onChange={onToggleProfile}
  >
    {#if isAuto}
      <span class="text-dark/65">&nbsp;· Auto</span>
    {/if}
  </CheckboxRow>

  <CheckboxRow
    label="Remove Chromatic Aberration"
    checked={editor.edits.lens.ca_enabled}
    disabled={!hasCa}
    onChange={onToggleCa}
  />

  <ParamSlider param={lensDistortion} disabled={!profileEnabled} />

  <ParamSlider param={lensVignetting} disabled={!profileEnabled} />

  <CheckboxRow
    label="Constrain Crop"
    checked={editor.lensView.constrain_crop}
    disabled={!profileEnabled}
    onChange={onToggleConstrain}
  />
</div>
