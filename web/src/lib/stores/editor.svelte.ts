import { getAsset } from '#lib/api/assets.ts';
import { getEdits, type WhiteBalanceSample } from '#lib/api/edits.ts';
import type { ClickPoint, MaskBox, MaskRange } from '#lib/api/masks.ts';
import { type PreviewMode } from '#lib/api/preview.ts';
import type { AutoScope } from '#lib/editor/autoScope.ts';
import type { CopyTool } from '#lib/editor/copyTools.ts';
import { fileHdr } from '#lib/editor/fileHdr.svelte.ts';
import { lastTouchedTool } from '#lib/editor/lastTouched.ts';
import { presetEdits, type PresetLook } from '#lib/edits/applyPreset.ts';
import { manifestToEdits } from '#lib/edits/manifest.ts';
import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
import { AiDenoiseTracker } from '#lib/stores/editor/aiDenoise.svelte.ts';
import { CameraProfiles } from '#lib/stores/editor/cameraProfiles.svelte.ts';
import { DepthPreview, type DepthTarget } from '#lib/stores/editor/depthPreview.ts';
import * as develop from '#lib/stores/editor/develop.svelte.ts';
import type { EditsPreview, EditsPreviewOwner } from '#lib/stores/editor/editsPreview.ts';
import { EditorExports } from '#lib/stores/editor/export.svelte.ts';
import type { GeometrySession } from '#lib/stores/editor/geometry.svelte.ts';
import * as geometry from '#lib/stores/editor/geometry.svelte.ts';
import { EditHistory, type EntryRestore } from '#lib/stores/editor/history.svelte.ts';
import { HistorySteps } from '#lib/stores/editor/historySteps.svelte.ts';
import { LensProfiles } from '#lib/stores/editor/lensProfiles.svelte.ts';
import * as maskGen from '#lib/stores/editor/maskGen.ts';
import * as maskRequest from '#lib/stores/editor/maskRequest.ts';
import * as maskLayers from '#lib/stores/editor/maskLayers.svelte.ts';
import type { MaskStroke, MaskWeightFrame } from '#lib/stores/editor/maskWeight.svelte.ts';
import { maskHover, weightTarget } from '#lib/stores/editor/maskHover.svelte.ts';
import * as metadata from '#lib/stores/editor/metadata.ts';
import { PresetApplied } from '#lib/stores/editor/presetApplied.svelte.ts';
import { presetFit } from '#lib/stores/editor/presetFit.ts';
import { PreviewEngine, type PreviewFrame } from '#lib/stores/editor/preview.svelte.ts';
import type { ViewSnapshot } from '#lib/stores/editor/previewEdge.ts';
import * as retouch from '#lib/stores/editor/retouch.ts';
import { SaveQueue } from '#lib/stores/editor/save.svelte.ts';
import { SnapshotStore } from '#lib/stores/editor/snapshots.svelte.ts';
import * as upright from '#lib/stores/editor/upright.ts';
import { VersionStore } from '#lib/stores/editor/versions.svelte.ts';
import { ViewportNav } from '#lib/stores/editor/viewport.ts';
import * as whiteBalance from '#lib/stores/editor/whiteBalance.svelte.ts';
import type { LabelColor } from '#lib/stores/labels.ts';
import { scopes } from '#lib/stores/scopes.svelte.ts';
import { ui, type BrushTool, type RetouchTool } from '#lib/stores/ui.svelte.ts';
import { loadFaceData } from '#lib/stores/zoomTargets.ts';
import type { AssetDetail, TagRef } from '#lib/types/asset.ts';
import {
  aiDenoiseActive,
  effectiveLens,
  isIdentity,
  MAX_RETOUCH_STROKES,
  neutralEdits,
  type AspectLock,
  type AsShotWhite,
  type CropRect,
  type DevelopSection,
  type Edits,
  type GeometryEdits,
  type LensEdits,
  type MaskComponent,
  type MaskComponentKind,
  type MaskComponentMode,
  type MaskedEditKey,
  type MaskLayer,
  type ResolvedHdr,
  type RetouchMode,
  type RetouchStroke,
  type Vec2f
} from '#lib/types/edits.ts';
import { defaultLinear, maskCapacity, type GeneratedSpec } from '#lib/types/masks.ts';
import type { PreviewMeta } from '#lib/types/preview.ts';
import type { BrushBuffer } from '#lib/utils/brush.ts';
import { errorMessage } from '#lib/utils/errors.ts';
import type { PanStep, ViewportMetrics } from '#lib/utils/imageViewport.ts';
import type { PerspectiveEdits } from '#lib/utils/perspective.ts';
import type { PreviewSurface } from '#lib/utils/previewSurface.ts';
import type { UprightGuide } from '#lib/utils/upright.ts';
import type { Roi } from '#lib/utils/viewGeometry.ts';
import { CompareControl } from '#lib/stores/editor/compareControl.svelte.ts';
import * as rangePicker from '#lib/stores/editor/rangePicker.ts';
import {
  rangePickerHidesOverlay,
  type RangePicker,
  type RangeSampleMode
} from '#lib/stores/editor/rangePicker.ts';
import type { RangeSample } from '#lib/editor/rangeSample.ts';
import type { Rgb } from '#lib/utils/oklab.ts';
import type { ColorSpaceOpt } from '#lib/api/export.ts';
import { exportSettings } from '#lib/panels/export/exportSettings.svelte.ts';

function unsupportedAssetMessage(type: string): string {
  if (type === 'VIDEO') return 'Videos are not supported in the editor.';
  if (type === 'AUDIO') return 'Audio files are not supported in the editor.';
  return 'This file format is not supported in the editor.';
}

class EditorStore {
  assetId = $state<string | null>(null);
  asset = $state<AssetDetail | null>(null);
  edits = $state<Edits>(neutralEdits());
  previewUrl = $state<string | null>(null);
  previewFrame = $state.raw<PreviewFrame | null>(null);
  clientEdge = 0;
  private previewMeta = $state<PreviewMeta | null>(null);

  get meta(): PreviewMeta | null {
    return this.previewMeta;
  }

  set meta(value: PreviewMeta | null) {
    const wasRaw = this.isRaw;
    this.previewMeta = value;
    if (value) this.previews.learnSourceHdr(value.source_hdr ?? null);
    if ((value?.is_raw === true) !== wasRaw) this.syncAiDenoise();
  }

  get isRaw(): boolean {
    return this.previewMeta?.is_raw === true;
  }

  get hdr(): ResolvedHdr {
    return fileHdr.resolve(this.edits.hdr);
  }

  readonly lensProfiles: LensProfiles = new LensProfiles(this);
  readonly cameraProfiles: CameraProfiles = new CameraProfiles(this);
  pending = $state(false);
  saving = $state(false);
  savedHash = $state<string>('');
  restoreCount = $state(0);
  saveError = $state<string | null>(null);
  hasEdits = $derived(!isIdentity(this.edits));
  lensView: LensEdits = $derived(
    effectiveLens(
      this.edits.lens,
      this.isRaw && this.lensProfiles.auto?.auto ? this.lensProfiles.auto.edits : null
    )
  );
  autoRunning = $state<AutoScope | null>(null);
  wbPicking = $state(false);
  wbBusy = $state(false);
  asShot = $state<AsShotWhite | null>(null);
  asShotError = $state<string | null>(null);
  asShotKey: string | null = null;
  error = $state<string | null>(null);
  unsupported = $state<string | null>(null);
  showingOriginal = $state(false);
  bypassedSection = $state<DevelopSection | null>(null);
  editsPreview = $state.raw<EditsPreview | null>(null);
  softProof = $state(false);
  gamutWarn = $state(false);
  proofSpace = $derived<ColorSpaceOpt | null>(
    this.softProof ? exportSettings.form.colorSpace : null
  );
  compareUrl = $state<string | null>(null);
  viewUrl = $state<string | null>(null);
  viewFrame = $state.raw<PreviewFrame | null>(null);
  viewRoi = $state<Roi | null>(null);
  viewNat = $state<{ w: number; h: number } | null>(null);
  geometrySession = $state<GeometrySession | null>(null);

  activeLayerId = $state<string | null>(null);
  activeMaskComponentId = $state<string | null>(null);
  maskGenerating = $state(false);
  maskError = $state<string | null>(null);
  maskRetry: (() => Promise<unknown>) | null = null;
  maskOverlayVisible = $state(true);
  maskRefineOpen = $state<Record<string, boolean>>({});
  rangePicker = $state<RangePicker | null>(null);
  maskOverlayHeld = $state(false);
  maskWeight = $state.raw<MaskWeightFrame | null>(null);
  maskStroke = $state<MaskStroke>('idle');
  maskOverlayLayerId = $derived(
    this.maskOverlayVisible &&
      !this.maskOverlayHeld &&
      !rangePickerHidesOverlay(this.rangePicker) &&
      !this.showingOriginal &&
      this.edits.masks.some((layer) => layer.id === this.activeLayerId)
      ? this.activeLayerId
      : null
  );
  maskWeightTarget = $derived(weightTarget(this, maskHover.target));
  brushBuffers = $state<Record<string, BrushBuffer>>({});
  brushBufferSource: Record<string, string> = {};
  clickTool = $state<{
    active: boolean;
    negative: boolean;
    box: boolean;
    layerId: string | null;
    mode: MaskComponentMode;
  }>({
    active: false,
    negative: false,
    box: false,
    layerId: null,
    mode: 'add'
  });
  polygonDraft = $state<{
    layerId: string | null;
    mode: MaskComponentMode;
    points: Vec2f[];
  } | null>(null);

  activeRetouchId = $state<string | null>(null);
  retouchAnchor = $state<Vec2f | null>(null);
  retouchSampling = $state(false);
  retouchSourceMissed = $state(false);

  get brushTool(): BrushTool {
    return ui.brushTool;
  }

  set brushTool(tool: BrushTool) {
    ui.setBrushTool(tool);
  }

  get retouchTool(): RetouchTool {
    return ui.retouchTool;
  }

  set retouchTool(tool: RetouchTool) {
    ui.setRetouchTool(tool);
  }

  private saves = new SaveQueue(this);
  private history = new EditHistory(this, this.saves);
  private previews = new PreviewEngine(this);
  private viewport = new ViewportNav(this);
  private depthPreview = new DepthPreview(this);
  readonly aiDenoise = new AiDenoiseTracker(() => this.onAiDenoiseReady());
  readonly snapshots = new SnapshotStore(this);
  readonly historySteps = new HistorySteps(this);
  readonly versions = new VersionStore(this);
  readonly exports = new EditorExports(this);
  readonly presetApplied = new PresetApplied(this, {
    steps: this.history,
    save: (edits, action) => this.saves.commit(edits, action, true)
  });
  readonly compare: CompareControl = new CompareControl(this, (wasOn) =>
    this.previews.compareChanged(wasOn)
  );

  get sourceRevision(): string {
    return this.aiDenoise.revision;
  }

  private onAiDenoiseReady(): void {
    this.previews.live();
    void editedThumbs.refresh().catch(() => undefined);
  }

  private syncAiDenoise(): void {
    this.aiDenoise.sync(this.assetId, this.isRaw && aiDenoiseActive(this.edits.detail));
  }

  initialised = $state(false);

  get sourceLong(): number {
    return this.previews.sourceLong;
  }

  get dragging(): boolean {
    return this.previews.dragActive;
  }

  get viewScale(): number | null {
    return this.previews.viewScale;
  }

  clearView(): void {
    this.previews.clearView();
  }

  onViewChange = (snap: ViewSnapshot, metrics: ViewportMetrics): void => {
    this.viewport.setMetrics(metrics);
    this.previews.onViewChange(snap);
  };

  setBaseImage = (element: PreviewSurface | null): void => this.viewport.setBaseImage(element);

  cycleZoom = (): void => this.viewport.cycleZoom();

  panBy = (step: PanStep): void => this.viewport.panBy(step);

  toggleSoftProof = (): void => {
    this.softProof = !this.softProof;
    if (!this.softProof) this.gamutWarn = false;
  };

  toggleGamutWarn = (): void => {
    this.gamutWarn = !this.gamutWarn;
    if (this.gamutWarn) this.softProof = true;
  };

  reproof = (): void => this.previews.reproof();

  toggleClipWarn = (): void => {
    ui.toggleClipWarn();
    this.previews.reproof();
  };

  toggleHdrRange = (): void => {
    ui.toggleHdrRange();
    this.previews.reproof();
  };

  async load(id: string): Promise<void> {
    if (this.assetId === id && this.initialised) return;
    await this.endGeometrySession();
    this.unload();
    this.assetId = id;
    this.error = null;
    this.unsupported = null;
    try {
      const [a, s] = await Promise.all([getAsset(id), getEdits(id)]);
      if (this.assetId !== id) return;
      this.asset = a;
      if (a.type !== 'IMAGE') {
        this.unsupported = unsupportedAssetMessage(a.type);
        this.initialised = true;
        return;
      }
      this.edits = manifestToEdits(s.manifest);
      this.savedHash = s.hash;
      this.saves.begin(id, s.hash);
      this.initialised = true;
      this.history.push($state.snapshot(this.edits) as Edits);
      void this.snapshots.load(id);
      this.lensProfiles.load(id);
      void loadFaceData(id);
      this.onLive();
    } catch (e) {
      this.error = errorMessage(e);
    }
  }

  retryPreview = (): void => {
    if (!this.assetId) return;
    this.error = null;
    this.previews.live();
  };

  unload(): void {
    this.previews.reset();
    this.compare.reset();
    this.viewport.reset();
    this.depthPreview.reset();
    void geometry.endSession(this);
    this.asset = null;
    this.meta = null;
    fileHdr.current = null;
    this.aiDenoise.reset();
    scopes.reset();
    this.lensProfiles.reset();
    this.asShot = null;
    this.asShotError = null;
    this.asShotKey = null;
    this.assetId = null;
    this.initialised = false;
    this.error = null;
    this.unsupported = null;
    this.edits = neutralEdits();
    this.saving = false;
    this.savedHash = '';
    this.saveError = null;
    this.saves.end();
    this.history.reset();
    this.snapshots.reset();
    this.historySteps.reset();
    this.versions.reset();
    this.presetApplied.drop();
    this.showingOriginal = false;
    this.bypassedSection = null;
    this.editsPreview = null;
    this.activeLayerId = null;
    this.activeMaskComponentId = null;
    this.maskRefineOpen = {};
    this.maskOverlayHeld = false;
    this.activeRetouchId = null;
    this.retouchAnchor = null;
    this.retouchSampling = false;
    this.retouchSourceMissed = false;
    this.rangePicker = null;
    maskLayers.stopClickTool(this);
    this.polygonDraft = null;
    maskRequest.endMaskSession(this);
    this.brushBuffers = {};
    this.brushBufferSource = {};
    this.exports.reset();
  }

  get canUndo(): boolean {
    return this.history.canUndo;
  }

  get canRedo(): boolean {
    return this.history.canRedo;
  }

  undo = (): void => this.history.undo();

  redo = (): void => this.history.redo();

  loadPersisted(): void {
    this.previews.loadPersisted();
  }

  bypassSection = (section: DevelopSection): void => {
    this.bypassedSection = section;
    this.previews.live();
  };

  endBypass = (): void => {
    this.bypassedSection = null;
    this.previews.live();
  };

  onLive = (): void => {
    this.previews.live();
    this.syncAiDenoise();
  };

  beginDrag = (): void => this.previews.beginDrag();

  endDrag = (): void => this.previews.endDrag();

  onPreview = (mode: PreviewMode): void => this.previews.preview(mode);

  endPreview = (): void => this.previews.live();

  onCommit = async (action?: string): Promise<void> => {
    if (!this.initialised || !this.saves.open) return;
    this.presetApplied.drop();
    const replaying = this.history.skipping;
    if (!replaying) this.history.push($state.snapshot(this.edits) as Edits);
    this.onLive();
    await this.saves.commit($state.snapshot(this.edits) as Edits, replaying ? undefined : action);
  };

  restoreHistoryEntry = (restore: EntryRestore): Promise<boolean> =>
    this.history.restoreEntry(restore);

  restoreSnapshot = (snapshotId: string, name: string): Promise<boolean> =>
    this.history.restoreSnapshot(snapshotId, name);

  retrySave = (): Promise<void> => this.saves.retry();

  settled = (): Promise<void> => this.saves.settled();

  canResetDevelop = $derived(develop.canResetDevelop(this));

  onReset = (): Promise<void> => develop.resetDevelop(this);

  canResetGeometry = $derived(geometry.canReset(this));

  resetGeometry = (): Promise<void> => geometry.reset(this);

  resetGeometryTransform = (): Promise<void> => geometry.resetTransform(this);

  copyEdits = (): void => develop.copyEdits(this, this.history.lastChange);

  get lastTouchedTool(): CopyTool | null {
    return lastTouchedTool(this.history.lastChange);
  }

  pasteEdits = (): Promise<void> => develop.pasteEdits(this);

  pasteOnly = (): void => develop.pasteOnly(this);

  canPaste = $derived(develop.canPaste(this));

  applyPreset = (preset: PresetLook, amount: number): Promise<void> => {
    this.editsPreview = null;
    return this.presetApplied.apply(preset, amount);
  };

  previewPreset = (preset: PresetLook, amount: number): void =>
    this.previewEdits(
      'preset',
      presetEdits($state.snapshot(this.edits) as Edits, preset, amount, presetFit(this, preset))
    );

  endPresetPreview = (): void => this.endEditsPreview('preset');

  previewEdits = (owner: EditsPreviewOwner, edits: Edits): void =>
    this.previews.showEdits({ owner, edits });

  endEditsPreview = (owner: EditsPreviewOwner): void => this.previews.endEdits(owner);

  get autoBusy(): boolean {
    return this.autoRunning !== null;
  }

  onAutoAdjust = (scope: AutoScope = 'all'): Promise<void> => develop.autoAdjust(this, scope);

  toggleWbPicker = (): void => whiteBalance.toggleWbPicker(this);

  cancelWbPicker = (): void => whiteBalance.cancelWbPicker(this);

  pickWhiteBalance = (sample: WhiteBalanceSample): Promise<void> =>
    whiteBalance.pickWhiteBalance(this, sample);

  onAutoWhiteBalance = (): Promise<void> => whiteBalance.autoWb(this);

  loadAsShot = (): void => whiteBalance.loadAsShot(this);

  maskCapacityFor = (layerId: string | null): ReturnType<typeof maskCapacity> =>
    maskLayers.maskCapacityFor(this, layerId);

  activeLayer = (): MaskLayer | null => maskLayers.activeLayer(this);

  setActiveLayer = (id: string | null): void => maskLayers.setActiveLayer(this, id);

  activeMaskComponent = (): MaskComponent | null => maskLayers.activeMaskComponent(this);

  setActiveMaskComponent = (id: string | null): void => maskLayers.setActiveMaskComponent(this, id);

  setMaskComponentFeather = (layerId: string, componentId: string, feather: number): void =>
    maskLayers.setMaskComponentFeather(this, layerId, componentId, feather);

  toggleMaskOverlay = (): void => maskLayers.toggleMaskOverlay(this);

  toggleLayerOverlay = (id: string): void => maskLayers.toggleLayerOverlay(this, id);

  holdMaskOverlay = (): void => {
    this.maskOverlayHeld = true;
  };

  releaseMaskOverlay = (): void => {
    this.maskOverlayHeld = false;
  };

  syncMaskWeight = (): void =>
    this.previews.syncWeight(
      this.maskWeightTarget?.layerId ?? null,
      this.maskWeightTarget?.componentId ?? null
    );

  beginMaskStroke = (): void => {
    this.maskStroke = 'painting';
  };

  endMaskStroke = (): void => {
    this.syncMaskWeight();
    this.previews.endWeightStroke();
  };

  setMaskRefineOpen = (layerId: string, open: boolean): void => {
    this.maskRefineOpen = { ...this.maskRefineOpen, [layerId]: open };
  };

  retouchFull = $derived(this.edits.retouch.length >= MAX_RETOUCH_STROKES);

  addRetouchStroke = (stroke: RetouchStroke): Promise<void> =>
    retouch.addRetouchStroke(this, stroke, MAX_RETOUCH_STROKES);

  updateRetouchStroke = (id: string, patch: Partial<RetouchStroke>): void =>
    retouch.updateRetouchStroke(this, id, patch);

  setRetouchStroke = async (
    id: string,
    patch: Partial<RetouchStroke>,
    commit: boolean
  ): Promise<void> => retouch.setRetouchStroke(this, id, patch, commit);

  commitRetouch = (): Promise<void> => retouch.commitRetouch(this);

  removeRetouchStroke = (id: string): Promise<void> => retouch.removeRetouchStroke(this, id);

  toggleRetouchStroke = (id: string): Promise<void> => retouch.toggleRetouchStroke(this, id);

  clearRetouch = (): Promise<void> => retouch.clearRetouch(this);

  beginRangePicker = (layerId: string, componentId: string): void =>
    rangePicker.beginRangePicker(this, layerId, componentId);

  cancelRangePicker = (): void => maskLayers.cancelRangePicker(this);

  previewRangeSample = (rgb: Rgb | null): void => rangePicker.previewRangeSample(this, rgb);

  clearRangeSamples = (): void => rangePicker.clearRangeSamples(this);

  commitRangeSample = (sample: RangeSample, mode: RangeSampleMode): Promise<void> =>
    rangePicker.commitRangeSample(this, sample, mode);

  addMaskLayer = (kind: MaskComponentKind = defaultLinear()): Promise<string | null> =>
    maskLayers.addMaskLayer(this, kind);

  removeMaskLayer = (id: string): Promise<void> => maskLayers.removeMaskLayer(this, id);

  duplicateMaskLayer = (id: string): Promise<string | null> =>
    maskLayers.duplicateMaskLayer(this, id);

  reorderMaskLayer = (id: string, toIndex: number): Promise<void> =>
    maskLayers.reorderMaskLayer(this, id, toIndex);

  reorderMaskComponent = (layerId: string, id: string, toIndex: number): Promise<void> =>
    maskLayers.reorderMaskComponent(this, layerId, id, toIndex);

  patchMaskLayer = (id: string, patch: Partial<MaskLayer>, live = true): void =>
    maskLayers.patchMaskLayer(this, id, patch, live);

  toggleMaskLayerEnabled = (id: string): Promise<void> =>
    maskLayers.toggleMaskLayerEnabled(this, id);

  renameMaskLayer = (id: string, name: string): Promise<void> =>
    maskLayers.renameMaskLayer(this, id, name);

  setMaskLayerAmount = (id: string, amount: number): void =>
    maskLayers.setMaskLayerAmount(this, id, amount);

  toggleMaskLayerInvert = (id: string): Promise<void> => maskLayers.toggleMaskLayerInvert(this, id);

  setMaskLayerEdit = (id: string, key: MaskedEditKey, value: number): void =>
    maskLayers.setMaskLayerEdit(this, id, key, value);

  resetMaskLayerEdits = (id: string): Promise<void> => maskLayers.resetMaskLayerEdits(this, id);

  beginPolygon = (layerId: string | null, mode: MaskComponentMode = 'add'): void =>
    maskLayers.beginPolygon(this, layerId, mode);

  addPolygonPoint = (point: Vec2f): void => maskLayers.addPolygonPoint(this, point);

  undoPolygonPoint = (): void => maskLayers.undoPolygonPoint(this);

  cancelPolygon = (): void => maskLayers.cancelPolygon(this);

  stopClickTool = (): void => maskLayers.stopClickTool(this);

  leaveMasks = (): void => maskLayers.leaveMasks(this);

  finishPolygon = (): Promise<void> => maskLayers.finishPolygon(this);

  addMaskComponent = async (
    layerId: string,
    kind: MaskComponentKind,
    mode: MaskComponentMode = 'add'
  ): Promise<string | null> => maskLayers.addMaskComponent(this, layerId, kind, mode);

  removeMaskComponent = (layerId: string, componentId: string): Promise<void> =>
    maskLayers.removeMaskComponent(this, layerId, componentId);

  patchMaskComponent = (
    layerId: string,
    componentId: string,
    patch: Partial<MaskComponent>,
    live = true
  ): void => maskLayers.patchMaskComponent(this, layerId, componentId, patch, live);

  updateMaskComponentKind = (
    layerId: string,
    componentId: string,
    kind: MaskComponentKind,
    live = true
  ): void => maskLayers.updateMaskComponentKind(this, layerId, componentId, kind, live);

  commitMasks = (): Promise<void> => maskLayers.commitMasks(this);

  setBrushTool = (patch: Partial<BrushTool>): void => maskLayers.setBrushTool(this, patch);

  setRetouchTool = (patch: Partial<RetouchTool>): void => retouch.setRetouchTool(this, patch);

  setRetouchMode = (mode: RetouchMode): void => retouch.setRetouchMode(this, mode);

  setRetouchAnchor = (point: Vec2f): void => retouch.setRetouchAnchor(this, point);

  clearRetouchAnchor = (): void => retouch.clearRetouchAnchor(this);

  toggleRetouchSampling = (): void => retouch.toggleRetouchSampling(this);

  markRetouchSourceMissing = (): void => retouch.markRetouchSourceMissing(this);

  ensureBrushBuffer = (componentId: string, rasterId: string | null): Promise<BrushBuffer> =>
    maskGen.ensureBrushBuffer(this, componentId, rasterId);

  addBrushLayer = (): Promise<string | null> => maskGen.addBrushLayer(this);

  addBrushComponent = (layerId: string, mode: MaskComponentMode = 'add'): Promise<string | null> =>
    maskGen.addBrushComponent(this, layerId, mode);

  commitBrushStroke = (layerId: string, componentId: string): Promise<void> =>
    maskGen.commitBrushStroke(this, layerId, componentId);

  addGeneratedComponent = (
    layerId: string,
    spec: GeneratedSpec,
    mode: MaskComponentMode = 'add',
    invert = false
  ): Promise<string | null> => maskGen.addGeneratedComponent(this, layerId, spec, mode, invert);

  addGeneratedLayer = (spec: GeneratedSpec, invert = false): Promise<string | null> =>
    maskGen.addGeneratedLayer(this, spec, invert);

  rebakeGeneratedComponent = (
    layerId: string,
    componentId: string,
    grow: number,
    feather: number,
    range?: MaskRange
  ): Promise<void> =>
    maskGen.rebakeGeneratedComponent(this, layerId, componentId, grow, feather, range);

  previewDepthRange = (target: DepthTarget): void => this.depthPreview.show(target);

  endDepthPreview = (): void => this.depthPreview.end();

  clickRefineComponent = (
    layerId: string,
    componentId: string,
    points: ClickPoint[]
  ): Promise<void> => maskGen.clickRefineComponent(this, layerId, componentId, points);

  clickRefineRaster = (
    layerId: string,
    componentId: string,
    points: ClickPoint[],
    subtract: boolean,
    bbox?: MaskBox
  ): Promise<void> => maskGen.clickRefineRaster(this, layerId, componentId, points, subtract, bbox);

  addClickLayer = (points: ClickPoint[], bbox?: MaskBox): Promise<string | null> =>
    maskGen.addClickLayer(this, points, bbox);

  addClickComponent = (
    layerId: string,
    points: ClickPoint[],
    mode: MaskComponentMode = 'add',
    bbox?: MaskBox
  ): Promise<string | null> => maskGen.addClickComponent(this, layerId, points, mode, bbox);

  addClickPoint = (x: number, y: number, positive: boolean): Promise<void> =>
    maskGen.addClickPoint(this, x, y, positive);

  addClickBox = (bbox: MaskBox): Promise<void> => maskGen.addClickBox(this, bbox);

  removeClickPoint = (index: number): Promise<void> => maskGen.removeClickPoint(this, index);

  retryMask = (): Promise<void> => maskRequest.retryMask(this);

  dismissMaskError = (): void => maskRequest.dismissMaskError(this);

  toggleFavorite = (): Promise<void> => metadata.toggleFavorite(this);

  setRating = (rating: number | null): Promise<void> => metadata.setRating(this, rating);

  addTag = (tag: TagRef): Promise<void> => metadata.addTag(this, tag);

  removeTag = (tagId: string): Promise<void> => metadata.removeTag(this, tagId);

  toggleReject = (): Promise<void> => metadata.toggleReject(this);

  setLabel = (color: LabelColor | null): Promise<void> => metadata.setLabel(this, color);

  createAndAddTag = (value: string): Promise<TagRef | null> =>
    metadata.createAndAddTag(this, value);

  clearFlags = (): Promise<void> => metadata.clearFlags(this);

  refreshScopes = (): void => this.previews.refreshBase();

  startGeometrySession = (): void => {
    this.compare.end();
    geometry.startSession(this);
  };

  endGeometrySession = (): Promise<void> => geometry.endSession(this);

  syncGeometrySession = (g: GeometryEdits): void => geometry.syncSession(this, g);

  refreshGeometryFrame = (edits: Edits): void => geometry.refreshFrame(this, edits);

  commitGeometry = (action: string): Promise<void> => geometry.commit(this, action);

  scheduleCropCommit = (): void => geometry.scheduleCropCommit(this);

  rotateStep = (delta: 90 | 270): void => geometry.rotateStep(this, delta);

  flipStep = (axis: 'h' | 'v'): void => geometry.flipStep(this, axis);

  updateGeometryDraftAngle = (angle: number): void => geometry.updateDraftAngle(this, angle);

  updateGeometryDraftPerspective = (patch: Partial<PerspectiveEdits>): void =>
    geometry.updateDraftPerspective(this, patch);

  updateGeometryDraftCrop = (crop: CropRect, keepRatio?: boolean): void =>
    geometry.updateDraftCrop(this, crop, keepRatio);

  setGeometryAspect = (aspect: AspectLock, action?: string): Promise<void> =>
    geometry.setAspect(this, aspect, action);

  flipGeometryAspect = (): Promise<void> => geometry.flipAspect(this);

  addUprightGuide = (guide: UprightGuide): Promise<void> => upright.addGuide(this, guide);

  moveUprightGuide = (index: number, guide: UprightGuide): Promise<void> =>
    upright.moveGuide(this, index, guide);

  removeUprightGuide = (index: number): Promise<void> => upright.removeGuide(this, index);

  noteDroppedUprightGuide = (degrees: number): void => upright.noteDroppedGuide(this, degrees);

  clearUprightGuides = (): void => upright.clearGuides(this);
}

export const editor = new EditorStore();
