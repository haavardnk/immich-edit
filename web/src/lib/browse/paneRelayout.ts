import { arrive, fadeIn, paddingBox } from '#lib/browse/zoomFlight.ts';
import { containBox, type Box } from '#lib/browse/zoomGeometry.ts';
import {
  animated,
  boxOf,
  copyPicture,
  loaded,
  placeGhost,
  settle,
  timing
} from '#lib/motion/photoGhost.ts';

type Spot = { box: Box; picture: HTMLCanvasElement };

type Slot = { id: string; frame: Element; target: HTMLElement };

const PANE = '[data-pane-id]';
const TRACK = '[data-testid="loupe-track"]';
const SHOWN = 'img:not([data-testid="loupe-neighbour"])';

function slotsIn(root: ParentNode, ids: readonly string[]): Slot[] {
  const panes = [...root.querySelectorAll<HTMLElement>(PANE)];
  if (panes.length > 0) {
    return panes.map((pane) => ({
      id: pane.dataset.paneId ?? '',
      frame: pane.firstElementChild ?? pane,
      target: pane
    }));
  }
  const track = root.querySelector<HTMLElement>(TRACK);
  const id = ids[0];
  return track && id ? [{ id, frame: track, target: track }] : [];
}

function spotOf(slot: Slot): Spot | null {
  const image = [...slot.target.querySelectorAll(SHOWN)].reverse().find(loaded);
  if (!image) return null;
  const box = containBox(boxOf(image), image.naturalWidth / image.naturalHeight);
  return { box, picture: copyPicture(image) };
}

function fadeAway(spot: Spot): void {
  const ghost = placeGhost(spot.picture, spot.box);
  settle(
    ghost.animate(
      [{ opacity: 1 }, { opacity: 0 }],
      timing('--transition-duration-fast', '--ease-exit', 'forwards')
    ),
    [ghost]
  );
}

function fly(slots: readonly Slot[], before: ReadonlyMap<string, Spot>): void {
  const kept = new Set(slots.map((slot) => slot.id));
  for (const [id, spot] of before) if (!kept.has(id)) fadeAway(spot);
  for (const slot of slots) {
    const spot = before.get(slot.id);
    if (!spot) {
      fadeIn(slot.target);
      continue;
    }
    const ratio = spot.picture.width / spot.picture.height;
    const end = containBox(paddingBox(slot.frame), ratio);
    arrive(slot.target, placeGhost(spot.picture, spot.box), spot.box, end);
  }
}

export class PaneRelayout {
  #shown: readonly string[] = [];
  #before: Map<string, Spot> | null = null;

  capture(active: boolean, root: ParentNode = document): void {
    this.#before = null;
    if (!active || this.#shown.length === 0 || !animated()) return;
    const spots = new Map<string, Spot>();
    for (const slot of slotsIn(root, this.#shown)) {
      const spot = spotOf(slot);
      if (spot) spots.set(slot.id, spot);
    }
    if (spots.size > 0) this.#before = spots;
  }

  land(ids: readonly string[], active: boolean, root: ParentNode = document): void {
    const before = this.#before;
    this.#before = null;
    this.#shown = ids;
    if (before && active) fly(slotsIn(root, ids), before);
  }
}
