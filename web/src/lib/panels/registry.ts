import { DESKTOP_PANELS } from '#lib/editor/params/catalog.ts';
import type { DesktopPanelId } from '#lib/editor/params/types.ts';
import type { Component } from 'svelte';
import BasicPanel from './Basic.svelte';
import CurvesPanel from './Curves.svelte';
import HdrPanel from './Hdr.svelte';
import HslPanel from './Hsl.svelte';
import ColorGradingPanel from './ColorGrading.svelte';
import BwPanel from './Bw.svelte';
import LutPanel from './Lut.svelte';
import DcpPanel from './Dcp.svelte';
import DetailPanel from './Detail.svelte';
import LensPanel from './Lens.svelte';
import LensBlurPanel from './LensBlur.svelte';
import EffectsPanel from './Effects.svelte';
import CurvePopOutButton from './curves/CurvePopOutButton.svelte';
import { targetToolOf } from '#lib/editor/targetTools.ts';
import type { TargetTool } from '#lib/stores/targetAdjust.svelte.ts';

export interface PanelDef {
  id: DesktopPanelId;
  title: string;
  component: Component;
  actions?: Component;
  target?: TargetTool;
  defaultOpen: boolean;
}

export const SCOPES_PANEL = 'scopes';

const COMPONENTS: Record<DesktopPanelId, Component> = {
  dcp: DcpPanel,
  basic: BasicPanel,
  hdr: HdrPanel,
  curves: CurvesPanel,
  hsl: HslPanel,
  'color-grading': ColorGradingPanel,
  bw: BwPanel,
  lut: LutPanel,
  detail: DetailPanel,
  lens: LensPanel,
  'lens-blur': LensBlurPanel,
  effects: EffectsPanel
};

const ACTIONS: Partial<Record<DesktopPanelId, Component>> = {
  curves: CurvePopOutButton
};

const DEFAULT_OPEN: readonly DesktopPanelId[] = ['basic'];

export const developPanels: PanelDef[] = DESKTOP_PANELS.map(({ id, title }) => ({
  id,
  title,
  component: COMPONENTS[id],
  actions: ACTIONS[id],
  target: targetToolOf(id) ?? undefined,
  defaultOpen: DEFAULT_OPEN.includes(id)
}));

const defaultOpenPanels = [
  SCOPES_PANEL,
  ...developPanels.filter((panel) => panel.defaultOpen).map((panel) => panel.id)
];

export function openDevelopPanels(stored: readonly string[] | null): Set<string> {
  return new Set(stored ?? defaultOpenPanels);
}
