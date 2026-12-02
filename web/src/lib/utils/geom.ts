import type { AspectLock, CropRect, GeometryEdits } from '../types/edits';
import { FULL_CROP } from '../types/edits';
import { IDENTITY_MAT3, mat3Apply, type Mat3 } from './perspective';

export interface Size {
  w: number;
  h: number;
}

export interface Point {
  x: number;
  y: number;
}

export function degToRad(deg: number): number {
  return (deg * Math.PI) / 180;
}

export function radToDeg(rad: number): number {
  return (rad * 180) / Math.PI;
}

export const MAX_STRAIGHTEN_DEG = 45;

export function clampStraighten(deg: number): number {
  return Math.max(-MAX_STRAIGHTEN_DEG, Math.min(MAX_STRAIGHTEN_DEG, deg));
}
export const MIN_CROP = 0.05;

export type CropHandle = 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';

export interface CropResize {
  ratio: number | null;
  fromCentre: boolean;
  stageAspect: number;
}

function handleSign(handle: CropHandle, low: 'w' | 'n', high: 'e' | 's'): -1 | 0 | 1 {
  if (handle.includes(high)) return 1;
  if (handle.includes(low)) return -1;
  return 0;
}

export function resizeCrop(
  start: CropRect,
  handle: CropHandle,
  dx: number,
  dy: number,
  { ratio, fromCentre, stageAspect }: CropResize
): CropRect {
  const kx = handleSign(handle, 'w', 'e');
  const ky = handleSign(handle, 'n', 's');
  const growth = fromCentre ? 2 : 1;
  let w = Math.max(MIN_CROP, start.w + kx * dx * growth);
  let h = Math.max(MIN_CROP, start.h + ky * dy * growth);
  if (ratio !== null) {
    if (kx === 0) w = (h * ratio) / stageAspect;
    else if (ky === 0) h = (w * stageAspect) / ratio;
    else if ((w * stageAspect) / h > ratio) h = (w * stageAspect) / ratio;
    else w = (h * ratio) / stageAspect;
  }
  const anchor = (from: number, size: number, next: number, k: -1 | 0 | 1): number => {
    if (fromCentre || k === 0) return from + (size - next) / 2;
    return k === -1 ? from + size - next : from;
  };
  return {
    x: anchor(start.x, start.w, w, kx),
    y: anchor(start.y, start.h, h, ky),
    w,
    h
  };
}

export function scaleCropAboutCentre(crop: CropRect, factor: number): CropRect {
  const scale = Math.max(factor, MIN_CROP / Math.min(crop.w, crop.h));
  const w = crop.w * scale;
  const h = crop.h * scale;
  return { x: crop.x + (crop.w - w) / 2, y: crop.y + (crop.h - h) / 2, w, h };
}

export function angleFromLine(p0: Point, p1: Point): number {
  const deg = (Math.atan2(p1.y - p0.y, p1.x - p0.x) * 180) / Math.PI;
  const tilt = ((((deg + 90) % 180) + 180) % 180) - 90;
  if (Math.abs(tilt) <= 45) return 0 - tilt;
  return tilt > 0 ? 90 - tilt : -90 - tilt;
}

export function rotatedBbox(sw: number, sh: number, angleDeg: number): Size {
  const a = degToRad(angleDeg);
  const c = Math.abs(Math.cos(a));
  const s = Math.abs(Math.sin(a));
  return { w: sw * c + sh * s, h: sw * s + sh * c };
}

export function aspectRatioFor(aspect: AspectLock, sw: number, sh: number): number | null {
  switch (aspect.kind) {
    case 'free':
      return null;
    case 'original':
      return sw / sh;
    case 'ratio':
      if (aspect.num === 0 || aspect.den === 0) return null;
      return aspect.num / aspect.den;
  }
}

export function pointInWarpedSource(
  p: Point,
  sw: number,
  sh: number,
  angleDeg: number,
  perspInv: Mat3 = IDENTITY_MAT3
): boolean {
  const bbox = rotatedBbox(sw, sh, angleDeg);
  const a = degToRad(angleDeg);
  const c = Math.cos(a);
  const s = Math.sin(a);
  const cx = bbox.w / 2;
  const cy = bbox.h / 2;
  const dx = p.x - cx;
  const dy = p.y - cy;
  const ux = dx * c + dy * s;
  const uy = -dx * s + dy * c;
  if (perspInv === IDENTITY_MAT3) {
    const hw = sw / 2;
    const hh = sh / 2;
    return Math.abs(ux) <= hw + 1e-3 && Math.abs(uy) <= hh + 1e-3;
  }
  const warped = mat3Apply(perspInv, [ux / sw + 0.5, uy / sh + 0.5]);
  const eu = 1e-3 / sw;
  const ev = 1e-3 / sh;
  return warped[0] >= -eu && warped[0] <= 1 + eu && warped[1] >= -ev && warped[1] <= 1 + ev;
}

export function cropRectInsideWarpedSource(
  rect: CropRect,
  sw: number,
  sh: number,
  angleDeg: number,
  perspInv: Mat3 = IDENTITY_MAT3
): boolean {
  const bbox = rotatedBbox(sw, sh, angleDeg);
  const x0 = rect.x * bbox.w;
  const y0 = rect.y * bbox.h;
  const x1 = (rect.x + rect.w) * bbox.w;
  const y1 = (rect.y + rect.h) * bbox.h;
  const corners: Point[] = [
    { x: x0, y: y0 },
    { x: x1, y: y0 },
    { x: x1, y: y1 },
    { x: x0, y: y1 }
  ];
  return corners.every((p) => pointInWarpedSource(p, sw, sh, angleDeg, perspInv));
}

export function cropPixelAspect(rect: CropRect, sw: number, sh: number, angleDeg: number): number {
  const bbox = rotatedBbox(sw, sh, angleDeg);
  return (rect.w * bbox.w) / Math.max(rect.h * bbox.h, 1e-9);
}

export function cropAtAspect(
  rect: CropRect,
  sw: number,
  sh: number,
  angleDeg: number,
  aspect: number
): CropRect {
  const bbox = rotatedBbox(sw, sh, angleDeg);
  const wPx = rect.w * bbox.w;
  const hPx = rect.h * bbox.h;
  const w = Math.min(wPx, hPx * aspect) / bbox.w;
  const h = Math.min(hPx, wPx / aspect) / bbox.h;
  return { x: rect.x + (rect.w - w) / 2, y: rect.y + (rect.h - h) / 2, w, h };
}

export function cropFits(
  rect: CropRect,
  sw: number,
  sh: number,
  angleDeg: number,
  perspInv: Mat3 = IDENTITY_MAT3
): boolean {
  return withinUnit(rect) && cropRectInsideWarpedSource(rect, sw, sh, angleDeg, perspInv);
}

export function largestInscribedRect(
  sw: number,
  sh: number,
  angleDeg: number,
  aspect: number,
  perspInv: Mat3 = IDENTITY_MAT3
): CropRect {
  const bbox = rotatedBbox(sw, sh, angleDeg);
  const target = Math.max(aspect, 1e-6);
  const bboxAspect = bbox.w / bbox.h;
  const baseW = bboxAspect >= target ? bbox.h * target : bbox.w;
  const baseH = bboxAspect >= target ? bbox.h : bbox.w / target;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 40; i++) {
    const mid = (lo + hi) / 2;
    const wPx = baseW * mid;
    const hPx = baseH * mid;
    const nx = (bbox.w - wPx) / 2 / bbox.w;
    const ny = (bbox.h - hPx) / 2 / bbox.h;
    const rect: CropRect = { x: nx, y: ny, w: wPx / bbox.w, h: hPx / bbox.h };
    if (cropRectInsideWarpedSource(rect, sw, sh, angleDeg, perspInv)) {
      lo = mid;
    } else {
      hi = mid;
    }
  }
  const wPx = baseW * lo;
  const hPx = baseH * lo;
  const nx = (bbox.w - wPx) / 2 / bbox.w;
  const ny = (bbox.h - hPx) / 2 / bbox.h;
  return {
    x: clamp01(nx),
    y: clamp01(ny),
    w: clamp01(wPx / bbox.w),
    h: clamp01(hPx / bbox.h)
  };
}

export function refitCropAtAspect(
  prev: CropRect,
  sw: number,
  sh: number,
  angleDeg: number,
  aspect: number,
  perspInv: Mat3 = IDENTITY_MAT3,
  grow = true
): CropRect {
  const bbox = rotatedBbox(sw, sh, angleDeg);
  const target = Math.max(aspect, 1e-6);
  const bboxAspect = bbox.w / bbox.h;
  const baseW = bboxAspect >= target ? bbox.h * target : bbox.w;
  const baseH = bboxAspect >= target ? bbox.h : bbox.w / target;
  const cxPx = (prev.x + prev.w / 2) * bbox.w;
  const cyPx = (prev.y + prev.h / 2) * bbox.h;
  let lo = 0;
  let hi = grow ? 1 : Math.min(1, (prev.w * bbox.w) / baseW, (prev.h * bbox.h) / baseH);
  let best: CropRect | null = null;
  for (let i = 0; i < 40; i++) {
    const t = (lo + hi) / 2;
    const wPx = baseW * t;
    const hPx = baseH * t;
    let x0 = cxPx - wPx / 2;
    let y0 = cyPx - hPx / 2;
    if (x0 < 0) x0 = 0;
    if (y0 < 0) y0 = 0;
    if (x0 + wPx > bbox.w) x0 = bbox.w - wPx;
    if (y0 + hPx > bbox.h) y0 = bbox.h - hPx;
    const rect: CropRect = {
      x: x0 / bbox.w,
      y: y0 / bbox.h,
      w: wPx / bbox.w,
      h: hPx / bbox.h
    };
    if (cropRectInsideWarpedSource(rect, sw, sh, angleDeg, perspInv)) {
      best = rect;
      lo = t;
    } else {
      hi = t;
    }
  }
  if (best && Math.min(best.w, best.h) >= Math.min(MIN_CROP, prev.w, prev.h)) return best;
  const anchor = largestInscribedRect(sw, sh, angleDeg, target, perspInv);
  if (anchor.w <= 0 || anchor.h <= 0) return anchor;
  const scale = Math.min(1, prev.w / anchor.w, prev.h / anchor.h);
  const w = anchor.w * scale;
  const h = anchor.h * scale;
  const sized: CropRect = {
    x: anchor.x + (anchor.w - w) / 2,
    y: anchor.y + (anchor.h - h) / 2,
    w,
    h
  };
  const toward = moveCropWithin({ x: cxPx / bbox.w - w / 2, y: cyPx / bbox.h - h / 2, w, h }, 0, 0);
  return constrainCropRect(toward, sized, sw, sh, angleDeg, perspInv, true);
}

export function quarterTurnCrop(crop: CropRect, clockwise: boolean): CropRect {
  return clockwise
    ? { x: 1 - crop.y - crop.h, y: crop.x, w: crop.h, h: crop.w }
    : { x: crop.y, y: 1 - crop.x - crop.w, w: crop.h, h: crop.w };
}

const UNIT_SLACK = 1e-9;

function withinUnit(rect: CropRect): boolean {
  return (
    rect.x >= -UNIT_SLACK &&
    rect.y >= -UNIT_SLACK &&
    rect.x + rect.w <= 1 + UNIT_SLACK &&
    rect.y + rect.h <= 1 + UNIT_SLACK
  );
}

function clipToUnit(candidate: CropRect): CropRect {
  const clipped: CropRect = {
    x: clamp01(candidate.x),
    y: clamp01(candidate.y),
    w: clamp01(candidate.w),
    h: clamp01(candidate.h)
  };
  if (clipped.x + clipped.w > 1) clipped.w = 1 - clipped.x;
  if (clipped.y + clipped.h > 1) clipped.h = 1 - clipped.y;
  return clipped;
}

export function moveCropWithin(start: CropRect, dx: number, dy: number): CropRect {
  return {
    ...start,
    x: Math.min(Math.max(start.x + dx, 0), Math.max(0, 1 - start.w)),
    y: Math.min(Math.max(start.y + dy, 0), Math.max(0, 1 - start.h))
  };
}

export function constrainCropRect(
  candidate: CropRect,
  previous: CropRect | null,
  sw: number,
  sh: number,
  angleDeg: number,
  perspInv: Mat3 = IDENTITY_MAT3,
  keepRatio = false
): CropRect {
  const fits = (rect: CropRect): boolean => cropFits(rect, sw, sh, angleDeg, perspInv);
  const clipped = keepRatio ? candidate : clipToUnit(candidate);
  if (fits(clipped)) return clipped;
  const base = previous ?? FULL_CROP;
  if (!fits(base)) {
    const aspect = cropPixelAspect(clipped, sw, sh, angleDeg);
    return largestInscribedRect(sw, sh, angleDeg, aspect, perspInv);
  }
  let lo = 0;
  let hi = 1;
  let best = base;
  for (let i = 0; i < 24; i++) {
    const t = (lo + hi) / 2;
    const r: CropRect = {
      x: base.x + (clipped.x - base.x) * t,
      y: base.y + (clipped.y - base.y) * t,
      w: base.w + (clipped.w - base.w) * t,
      h: base.h + (clipped.h - base.h) * t
    };
    if (fits(r)) {
      best = r;
      lo = t;
    } else {
      hi = t;
    }
  }
  return best;
}

export function clamp01(v: number): number {
  if (v < 0) return 0;
  if (v > 1) return 1;
  return v;
}

export function croppedOutputSize(geometry: GeometryEdits, sourceW: number, sourceH: number): Size {
  const quarter = geometry.rotate === 90 || geometry.rotate === 270;
  const bbox = rotatedBbox(
    quarter ? sourceH : sourceW,
    quarter ? sourceW : sourceH,
    geometry.rotate_angle
  );
  const crop = geometry.crop ?? FULL_CROP;
  return {
    w: Math.max(1, Math.round(crop.w * bbox.w)),
    h: Math.max(1, Math.round(crop.h * bbox.h))
  };
}
