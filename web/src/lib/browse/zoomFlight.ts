import { boxShift, onScreen, type Box } from '#lib/browse/zoomGeometry.ts';
import { layout } from '#lib/device/layout.svelte.ts';
import {
  boxOf,
  clearGhosts,
  layer,
  loaded,
  settle,
  timing,
  viewport,
  whenShown
} from '#lib/motion/photoGhost.ts';

export type Tile = { image: HTMLImageElement; box: Box; ratio: number };

export type Home = { id: string; box: Box; place: () => HTMLElement };

const SCRIM = '[data-loupe-scrim]';
const BACKDROP = 'pointer-events-none fixed inset-0 z-50 bg-image-canvas';
const SHOWN = 'img:not([data-testid="loupe-neighbour"])';
const READY_MS = 1500;

export function tileOf(id: string): Tile | null {
  const image = document.querySelector(`[data-asset-id="${CSS.escape(id)}"] img`);
  if (!loaded(image)) return null;
  const box = boxOf(image);
  if (!onScreen(box, viewport())) return null;
  return {
    image,
    box,
    ratio: image.naturalWidth / image.naturalHeight
  };
}

export function paddingBox(element: Element): Box {
  const { left, top } = element.getBoundingClientRect();
  return {
    left: left + element.clientLeft,
    top: top + element.clientTop,
    width: element.clientWidth,
    height: element.clientHeight
  };
}

export function backdropNow(): number {
  const scrim = document.querySelector(SCRIM);
  return scrim ? Number(getComputedStyle(scrim).opacity) : 1;
}

export function hide(tile: Tile, motion: KeyframeAnimationOptions): void {
  tile.image.animate([{ opacity: 0 }, { opacity: 0 }], {
    ...motion,
    fill: 'none'
  });
}

export function flightDuration(): string {
  return layout.mode === 'touch' ? '--transition-duration-slow' : '--transition-duration-base';
}

export function flightTiming(fill?: FillMode): KeyframeAnimationOptions {
  return timing(flightDuration(), '--ease-emphasized', fill);
}

export function fadeIn(root: HTMLElement): void {
  root.animate(
    [{ opacity: 0 }, { opacity: 1 }],
    timing('--transition-duration-base', '--ease-standard')
  );
}

function shownIn(target: Element): HTMLImageElement | null {
  const image = [...target.querySelectorAll(SHOWN)].at(-1);
  return image instanceof HTMLImageElement ? image : null;
}

export function arrive(target: Element, from: HTMLElement, start: Box, end: Box): void {
  const hold = target.animate([{ opacity: 0 }, { opacity: 0 }], {
    duration: READY_MS * 2,
    fill: 'forwards'
  });
  const flight = from.animate(
    [boxShift(start, start), boxShift(start, end)],
    flightTiming('forwards')
  );
  void flight.finished
    .catch(() => undefined)
    .then(() => whenShown(shownIn(target), READY_MS))
    .then(() => {
      hold.cancel();
      settle(
        from.animate(
          [{ opacity: 1 }, { opacity: 0 }],
          timing('--transition-duration-fast', '--ease-exit', 'forwards')
        ),
        [from]
      );
    });
}

export function flyHome(backdrop: number, homes: readonly Home[]): void {
  if (homes.length === 0) return;
  clearGhosts();
  const cover = layer(document.createElement('div'), BACKDROP);
  cover.style.opacity = String(backdrop);
  const flights = homes.map((home) => ({ home, image: home.place() }));
  requestAnimationFrame(() => {
    if (!cover.isConnected) return;
    const motion = flightTiming('forwards');
    settle(cover.animate([{ opacity: backdrop }, { opacity: 0 }], motion), [cover]);
    for (const { home, image } of flights) {
      if (!image.isConnected) continue;
      const tile = tileOf(home.id);
      if (tile) hide(tile, motion);
      const frames: Keyframe[] = tile
        ? [boxShift(home.box, home.box), boxShift(home.box, tile.box)]
        : [
            { opacity: 1, transform: 'scale(1)' },
            { opacity: 0, transform: 'scale(0.96)' }
          ];
      settle(image.animate(frames, motion), [image]);
    }
  });
}
