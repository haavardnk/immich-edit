<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { onNavigate } from '$app/navigation';
  import type { Snippet } from 'svelte';
  import DesktopBrowseShell from '#lib/components/shell/desktop/DesktopBrowseShell.svelte';
  import TouchBrowseShell from '#lib/components/shell/touch/TouchBrowseShell.svelte';
  import WideBrowseShell from '#lib/components/shell/wide/WideBrowseShell.svelte';
  import KeybindsHelp from './shortcuts/KeybindsHelp.svelte';
  import CopyDialog from './CopyDialog.svelte';
  import MetadataConsentDialog from './MetadataConsentDialog.svelte';
  import TrashDialog from './TrashDialog.svelte';
  import SignOutConfirm from './SignOutConfirm.svelte';
  import JobsOverlay from '#lib/components/jobs/JobsOverlay.svelte';
  import JobsTabStatus from '#lib/components/jobs/JobsTabStatus.svelte';
  import AlbumConfirmDialog from '#lib/components/library/AlbumConfirmDialog.svelte';
  import AlbumDetailsDialog from '#lib/components/library/AlbumDetailsDialog.svelte';
  import TagConfirmDialog from '#lib/components/library/TagConfirmDialog.svelte';
  import TagDetailsDialog from '#lib/components/library/TagDetailsDialog.svelte';
  import LocationPickerDialog from '#lib/components/map/LocationPickerDialog.svelte';
  import CaptureTimeDialog from '#lib/components/metadata/CaptureTimeDialog.svelte';
  import DescriptionDialog from '#lib/components/metadata/DescriptionDialog.svelte';
  import PasteMetadataDialog from '#lib/components/metadata/PasteMetadataDialog.svelte';
  import Loupe from '#lib/components/browse/Loupe.svelte';
  import PeekView from '#lib/components/browse/PeekView.svelte';
  import { peek } from '#lib/browse/peek.svelte.ts';
  import { browsing } from '#lib/stores/browsing.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { leaveLoupeOnNavigate } from '#lib/browse/loupeActions.ts';
  import { closedQuietly, returnToLoupe } from '#lib/browse/loupeAway.svelte.ts';
  import type { PageTurn } from '#lib/navigation/pageTransition.ts';
  import { zoomOut } from '#lib/browse/loupeZoom.ts';
  import { enteringEditor, handoffId, holdPhoto } from '#lib/browse/photoHandoff.ts';
  import { touchUi } from '#lib/stores/touchUi.svelte.ts';
  import { onEditorRoute, onImportRoute } from '#lib/utils/route.ts';
  import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
  import { hdrFiles } from '#lib/stores/hdrFiles.svelte.ts';
  import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';
  import { preferences } from '#lib/stores/preferences.svelte.ts';
  import { jobs } from '#lib/stores/jobs.svelte.ts';
  import { places } from '#lib/stores/places.svelte.ts';
  import { keepCopying } from '#lib/import/awake.svelte.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { animatePageChange } from '#lib/navigation/pageTransition.ts';

  let { children }: { children: Snippet } = $props();

  const onEditor = $derived(onEditorRoute());
  const onImport = $derived(onImportRoute());
  const peeked = $derived(peek.id ? browsing.find(peek.id) : null);

  let loupeShown: string | null = null;

  $effect(() => {
    if (hdrDisplay.grid || preferences.overlay.icons.includes('hdr')) void hdrFiles.loadOnce();
  });

  function holdImport(event: BeforeUnloadEvent): void {
    if (importModule.copying.length > 0) event.preventDefault();
  }

  keepCopying();

  onMount(() => {
    void editedThumbs.loadOnce();
    void jobs.load();
    void places.ensure();
  });

  onNavigate((navigation) => {
    peek.hide();
    browseView.navigated(navigation.from?.url, navigation.to?.url);
    holdPhoto(handoffId(navigation.from?.url, navigation.to?.url));
    let turn: PageTurn | null = null;
    if (navigation.to) {
      const from = navigation.from?.url;
      const to = navigation.to.url;
      turn = returnToLoupe(from, to, navigation) ?? leaveLoupeOnNavigate(from, to, navigation);
    }
    if (enteringEditor(navigation.from?.url, navigation.to?.url)) {
      ui.startEditing(layout.mode === 'touch');
      touchUi.startDevelop();
    }
    return animatePageChange(navigation, layout.compact, turn);
  });

  $effect.pre(() => {
    browseView.setLayout({ mode: layout.mode, compact: layout.compact });
  });

  $effect.pre(() => {
    const id = browseView.loupeId;
    const closed = loupeShown;
    loupeShown = id;
    if (
      closed &&
      !id &&
      untrack(() => browseView.editorReturnLoupeId) === null &&
      !closedQuietly(closed)
    )
      zoomOut(closed);
  });

  $effect(() => {
    document.documentElement.classList.toggle('grey-canvas', ui.greyCanvas);
  });
</script>

<svelte:window onbeforeunload={holdImport} />

<div class="contents" inert={browseView.loupeId !== null && !browseView.loupeBehindEditor}>
  {#if onEditor || onImport}
    {@render children()}
  {:else if layout.compact}
    <TouchBrowseShell>
      {@render children()}
    </TouchBrowseShell>
  {:else if layout.wide}
    <WideBrowseShell>
      {@render children()}
    </WideBrowseShell>
  {:else}
    <DesktopBrowseShell>
      {@render children()}
    </DesktopBrowseShell>
  {/if}
</div>

<KeybindsHelp />
<CopyDialog />
<MetadataConsentDialog />
<TrashDialog />
<AlbumDetailsDialog />
<AlbumConfirmDialog />
<TagDetailsDialog />
<TagConfirmDialog />
<LocationPickerDialog />
<CaptureTimeDialog />
<DescriptionDialog />
<PasteMetadataDialog />
<JobsOverlay />
<JobsTabStatus />
<SignOutConfirm />
{#if browseView.loupeId}
  <Loupe />
{/if}
{#if peeked}
  <PeekView asset={peeked} />
{/if}
