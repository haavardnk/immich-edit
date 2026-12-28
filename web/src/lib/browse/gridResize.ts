import { gridSizeHud } from '#lib/browse/gridSizeHud.svelte.ts';
import { steppedGridSize, type GridSize } from '#lib/browse/gridSizes.ts';
import { gridAnchor } from '#lib/browse/gridAnchor.ts';
import type { Point } from '#lib/gestures/point.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';

export type GridResizeOrigin = { anchor?: Point; hud?: Point };

export function resizeGrid(size: GridSize, anchor: Point | null = null): void {
  if (size === browseView.gridSize) return;
  const settle = gridAnchor.get()?.(anchor);
  browseView.setGridSize(size);
  settle?.();
}

export function stepGrid(delta: number, origin: GridResizeOrigin = {}): void {
  if (delta === 0) return;
  resizeGrid(steppedGridSize(browseView.gridSize, delta), origin.anchor);
  gridSizeHud.show(origin.hud ?? null);
}
