import { PanelWidth } from '#lib/stores/panelWidth.svelte.ts';

export const sourcePanel = new PanelWidth('immich-edit:importSource', {
  min: 180,
  max: 400,
  start: 216
});

export const optionsPanel = new PanelWidth('immich-edit:importOptions', {
  min: 260,
  max: 520,
  start: 288
});
