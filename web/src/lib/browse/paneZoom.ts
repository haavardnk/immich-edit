import {
  arrive,
  fadeIn,
  flightTiming,
  hide,
  paddingBox,
  tileOf,
  type Home
} from '#lib/browse/zoomFlight.ts';
import { containBox } from '#lib/browse/zoomGeometry.ts';
import { boxOf, copyPicture, ghost, loaded, placeGhost } from '#lib/motion/photoGhost.ts';

const PANE = '[data-pane-id]';

function panesIn(root: ParentNode): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(PANE)];
}

function frameOf(pane: HTMLElement): Element {
  return pane.firstElementChild ?? pane;
}

export function zoomPanesIn(root: HTMLElement): boolean {
  const panes = panesIn(root);
  if (panes.length === 0) return false;
  for (const pane of panes) {
    const tile = tileOf(pane.dataset.paneId ?? '');
    if (!tile) continue;
    const end = containBox(paddingBox(frameOf(pane)), tile.ratio);
    arrive(pane, ghost(tile.image, tile.box), tile.box, end);
    hide(tile, flightTiming());
  }
  fadeIn(root);
  return true;
}

function homeOf(pane: HTMLElement): Home | null {
  const id = pane.dataset.paneId ?? '';
  const image = [...pane.querySelectorAll('img')].reverse().find(loaded);
  if (image) {
    const box = containBox(boxOf(image), image.naturalWidth / image.naturalHeight);
    const picture = copyPicture(image);
    return { id, box, place: () => placeGhost(picture, box) };
  }
  const tile = tileOf(id);
  if (!tile) return null;
  const box = containBox(paddingBox(frameOf(pane)), tile.ratio);
  return { id, box, place: () => ghost(tile.image, box) };
}

export function paneHomes(): Home[] {
  return panesIn(document).flatMap((pane) => homeOf(pane) ?? []);
}
