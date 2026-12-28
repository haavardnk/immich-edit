import { PanelWidth } from '#lib/stores/panelWidth.svelte.ts';

export const mapPanel = new PanelWidth('immich-edit:mapPanel', { min: 280, max: 640, start: 360 });
