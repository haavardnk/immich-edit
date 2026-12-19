<script lang="ts">
  import { toggleEditorFullscreen } from '#lib/editor/fullscreen.ts';
  import { untrack } from 'svelte';
  import Notice from '#lib/components/Notice.svelte';
  import Viewer from '#lib/components/editor/Viewer.svelte';
  import Filmstrip from '#lib/components/shell/Filmstrip.svelte';
  import { provideSliderFocus } from '#lib/components/editor/controls/sliderFocus.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import { PARAMS } from '#lib/editor/params/catalog.ts';
  import type { ViewerAdjust } from '#lib/editor/viewerGestures.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { touchUi } from '#lib/stores/touchUi.svelte.ts';
  import { valueEntry, type ValueEntryTarget } from '#lib/stores/valueEntry.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';
  import FocusBar from './FocusBar.svelte';
  import ModeBar from './ModeBar.svelte';
  import TouchEditorBar from './TouchEditorBar.svelte';
  import TouchPanel from './TouchPanel.svelte';
  import Tray from './Tray.svelte';
  import ValueKeypad from './ValueKeypad.svelte';
  import RatioKeys from './crop/RatioKeys.svelte';
  import { touchMode } from './modes';
  import { ratioEntry } from '#lib/panels/geometry/ratioEntry.svelte.ts';
  import { focusAdjust } from './focusAdjust';
  import { viewportInset, windowViewport } from '#lib/components/sheet/visualViewport.svelte.ts';
  import CompareBar from '#lib/components/editor/compare/CompareBar.svelte';
  import FloatingScope from '#lib/components/editor/FloatingScope.svelte';
  import HdrRangeLegend from '#lib/components/editor/HdrRangeLegend.svelte';
  import PhotoInfoSheet from '#lib/components/browse/info/PhotoInfoSheet.svelte';
  import { infoSheetInset, infoSheetMotion } from '#lib/browse/loupeLayout.ts';
  import { paintSize } from '#lib/editor/paintSize.ts';
  import { editorInfoAsset } from '#lib/editor/editorInfo.ts';
  import BrushSizeRail from './BrushSizeRail.svelte';
  import RetouchSourceBanner from './retouch/RetouchSourceBanner.svelte';
  import { toolOpen } from '#lib/stores/editor/toolOpen.ts';
  import ToolStrip from './ToolStrip.svelte';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { IconButton } from '@immich/ui';
  import { mdiFullscreenExit } from '@mdi/js';

  provideSliderFocus({ focus: (param) => touchUi.focus(param.id) });

  const arrangement = $derived(layout.wide ? 'inspector' : layout.landscape ? 'side' : 'stack');
  const stack = $derived(arrangement === 'stack');
  const focused = $derived(PARAMS.find((param) => param.id === touchUi.focused) ?? null);
  const chrome = $derived(!ui.fullscreen && !focused);
  const railSize = $derived(
    !focused && (ui.fullscreen || arrangement !== 'inspector') ? paintSize() : null
  );
  const stripTool = $derived(
    ui.rightCollapsed && !ui.presetStrip && (ui.editorTab === 'retouch' || ui.editorTab === 'masks')
  );
  const width = $derived(arrangement === 'inspector' ? 'w-90' : 'w-75');
  let available = $state(0);
  let region = $state<HTMLElement>();
  let bar = $state(0);
  const keyboard = viewportInset();
  const lift = $derived(touchUi.searching ? bar : 0);
  const infoAsset = $derived(editorInfoAsset());
  const infoInset = $derived(ui.editorInfoOpen && !ui.fullscreen && infoAsset !== null);
  const docked = $derived(touchUi.searching ? available + keyboard.bottom - bar : available);

  const ratioKeys = $derived(ratioEntry.open && touchMode() === 'geometry');
  let ratioKeysMounted = $state(0);
  const bottom = $derived.by(() => {
    if (focused) return 'focus';
    if (valueEntry.target) return 'entry';
    if (ratioKeys) return 'ratio';
    return chrome && !touchUi.searching ? 'modes' : null;
  });

  $effect(() => {
    if (touchUi.searching) return keyboard.watch(windowViewport());
  });

  $effect(() => {
    void bottom;
    void ratioKeysMounted;
    if (region) available = region.clientHeight;
  });

  $effect(() => {
    if (ui.editorInfoOpen && layout.phone) untrack(ui.collapsePanels);
  });

  function adjust(): ViewerAdjust | null {
    const param = focused;
    if (!param || param.inactive?.(editor.edits, editor.isRaw)) return null;
    return focusAdjust(param);
  }

  function tapPhoto(): void {
    if (!focused && !paintSize()) toggleEditorFullscreen();
  }

  function twoFingerTap(): void {
    if (!focused) toggleEditorFullscreen();
  }
</script>

{#snippet keypad(entry: ValueEntryTarget)}
  {#key entry}
    <ValueKeypad target={entry} />
  {/key}
{/snippet}

<div
  class="app-frame flex flex-col overflow-hidden bg-editor-chrome [--color-editor-chrome:var(--color-light)] [--color-editor-panel:var(--color-light-50)] {stack
    ? 'pb-0!'
    : ''}"
  data-arrangement={arrangement}
>
  {#if editor.error}
    <Notice message={editor.error} class="mx-4 my-2 text-xs" />
  {/if}
  {#if chrome && arrangement !== 'side'}
    <TouchEditorBar filename={arrangement === 'inspector'} />
  {/if}
  <div
    class="flex min-h-0 flex-1 {stack ? 'flex-col' : 'flex-row'}"
    bind:this={region}
    bind:clientHeight={available}
  >
    <div
      class="relative flex min-h-0 min-w-0 flex-1 flex-col motion-safe:transition-[padding] {infoSheetMotion(
        infoInset
      )}"
      style={infoSheetInset(infoInset, stack ? `${bar}px` : '0px')}
    >
      <Viewer ontap={tapPhoto} ontwofingertap={twoFingerTap} {adjust}>
        {#if layout.phone}<FloatingScope yieldToSliders />{/if}
        <HdrRangeLegend yieldToSliders />
      </Viewer>
      {#if railSize}
        <BrushSizeRail size={railSize} />
      {/if}
      {#if ui.fullscreen}
        <IconButton
          size="large"
          shape="round"
          variant="ghost"
          color="secondary"
          class="absolute top-[calc(0.75rem+var(--safe-top))] right-[calc(0.75rem+var(--safe-right))] z-30 bg-black/50 text-white backdrop-blur-md"
          icon={mdiFullscreenExit}
          title=""
          aria-label={hint('Exit fullscreen', 'fullscreen')}
          onclick={toggleEditorFullscreen}
        />
      {/if}
      {#if chrome && toolOpen('retouch')}
        <RetouchSourceBanner />
      {/if}
      {#if chrome && editor.compare.mode !== 'off'}
        <CompareBar />
      {/if}
      {#if editor.showingOriginal}
        <span
          role="status"
          class="pointer-events-none absolute left-1/2 z-20 -translate-x-1/2 rounded-full bg-editor-chrome/80 px-3 py-1 text-xs font-medium text-light-950 {arrangement ===
          'side'
            ? 'top-15'
            : 'top-3'}"
        >
          Original
        </span>
      {/if}
      {#if chrome && arrangement === 'side'}
        <TouchEditorBar floating />
      {/if}
      {#if focused && !stack}
        <FocusBar param={focused} />
      {/if}
      {#if chrome && arrangement === 'inspector' && touchUi.filmstrip && editor.assetId}
        <Filmstrip />
      {/if}
      {#if chrome && !stack && stripTool}
        <ToolStrip />
      {/if}
    </div>
    {#if stack}
      {#if chrome}
        {#if !ui.rightCollapsed}
          <Tray {available} {docked} {lift} hold={ratioKeys || ratioKeysMounted > 0} />
        {:else if stripTool}
          <ToolStrip />
        {/if}
      {/if}
    {:else if chrome}
      {#if !ui.rightCollapsed}
        <aside
          aria-label="Adjustments"
          transition:reveal={{ axis: 'x' }}
          class="flex min-h-0 shrink-0 overflow-hidden border-l border-hairline bg-editor-panel"
        >
          <div class="flex min-h-0 shrink-0 flex-col {width}">
            <TouchPanel stacked={arrangement === 'inspector'} />
            {#if valueEntry.target}
              {@render keypad(valueEntry.target)}
            {:else if ratioKeys}
              <RatioKeys />
            {/if}
          </div>
        </aside>
      {/if}
      <ModeBar rail filmstrip={arrangement === 'inspector'} />
    {/if}
  </div>
  {#if stack}
    {#if focused}
      <FocusBar param={focused} />
    {:else if valueEntry.target}
      {@render keypad(valueEntry.target)}
    {:else if ratioKeys}
      <RatioKeys mounted={(delta) => (ratioKeysMounted += delta)} />
    {:else if chrome && !touchUi.searching && ratioKeysMounted === 0}
      <div class="shrink-0" bind:clientHeight={bar} in:appear><ModeBar /></div>
    {/if}
  {/if}
  {#if touchUi.searching}
    <div class="shrink-0" style:height="{keyboard.bottom}px"></div>
  {/if}
</div>

<PhotoInfoSheet
  asset={infoAsset}
  open={ui.editorInfoOpen}
  onclose={() => (ui.editorInfoOpen = false)}
/>
