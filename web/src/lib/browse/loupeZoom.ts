import { paneHomes, zoomPanesIn } from '#lib/browse/paneZoom.ts';
import { takePhoto } from '#lib/browse/photoHandoff.ts';
import {
  arrive,
  backdropNow,
  fadeIn,
  flightTiming,
  flyHome,
  hide,
  tileOf
} from '#lib/browse/zoomFlight.ts';
import { containBox, type Box } from '#lib/browse/zoomGeometry.ts';
import {
  animated,
  boxOf,
  clearGhosts,
  copyPicture,
  ghost,
  loaded,
  placeGhost
} from '#lib/motion/photoGhost.ts';

type Shot = { id: string; box: Box; picture: HTMLCanvasElement; backdrop: number };

const TRACK = '[data-testid="loupe-track"]';
const SOURCE = `${TRACK} img:not([data-testid="loupe-neighbour"])`;

let captured: Shot | null = null;
let still: string | null = null;

function snapshot(id: string): Shot | null {
  const image = [...document.querySelectorAll(SOURCE)].reverse().find(loaded);
  if (!image) return null;
  const box = containBox(boxOf(image), image.naturalWidth / image.naturalHeight);
  return { id, box, picture: copyPicture(image), backdrop: backdropNow() };
}

export function skipZoomIn(id: string): void {
  still = id;
}

export function zoomIn(id: string | null, root: HTMLElement): void {
  const skip = id !== null && still === id;
  still = null;
  if (skip) return;
  const handed = id ? takePhoto(id) : null;
  if (!id || !animated()) return;
  clearGhosts();
  const track = root.querySelector(TRACK);
  if (handed && track) {
    const end = containBox(boxOf(track), handed.ratio);
    arrive(track, placeGhost(handed.picture, handed.box), handed.box, end);
    return;
  }
  if (!track && zoomPanesIn(root)) return;
  const tile = tileOf(id);
  if (tile && track) {
    arrive(track, ghost(tile.image, tile.box), tile.box, containBox(boxOf(track), tile.ratio));
    hide(tile, flightTiming());
  }
  fadeIn(root);
}

export function captureLoupe(id: string): void {
  captured = animated() ? snapshot(id) : null;
}

type Origin = { box: Box; backdrop: number; place: () => HTMLElement };

function originOf(id: string, loupe: Shot | null): Origin | null {
  const handed = takePhoto(id);
  if (handed) {
    const track = document.querySelector(TRACK);
    const box = track ? containBox(boxOf(track), handed.ratio) : handed.box;
    return { box, backdrop: 1, place: () => placeGhost(handed.picture, box) };
  }
  const shot = loupe ?? snapshot(id);
  if (shot) {
    return {
      box: shot.box,
      backdrop: shot.backdrop,
      place: () => placeGhost(shot.picture, shot.box)
    };
  }
  return fromTile(id);
}

function fromTile(id: string): Origin | null {
  const tile = tileOf(id);
  const track = document.querySelector(TRACK);
  if (!tile || !track) return null;
  const box = containBox(boxOf(track), tile.ratio);
  return { box, backdrop: backdropNow(), place: () => ghost(tile.image, box) };
}

export function zoomOut(id: string): void {
  const loupe = captured?.id === id ? captured : null;
  captured = null;
  if (!animated()) return;
  const panes = paneHomes();
  if (panes.length > 0) {
    flyHome(backdropNow(), panes);
    return;
  }
  const origin = originOf(id, loupe);
  if (origin) flyHome(origin.backdrop, [{ id, box: origin.box, place: origin.place }]);
}
