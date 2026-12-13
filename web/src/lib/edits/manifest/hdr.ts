import { HDR_HEADROOM, NEUTRAL_HDR, hdrIsDefault, type Edits } from '#lib/types/edits.ts';

export function encodeHdr(edits: Edits, ops: Record<string, unknown>): void {
  if (hdrIsDefault(edits.hdr)) return;
  ops.hdr = { ...edits.hdr };
}

function headroom(value: unknown): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) return NEUTRAL_HDR.headroom_stops;
  return Math.min(HDR_HEADROOM.max, Math.max(HDR_HEADROOM.min, value));
}

export function decodeHdr(ops: Record<string, unknown>, edits: Edits): void {
  const raw = ops.hdr;
  if (!raw || typeof raw !== 'object') return;
  const doc = raw as Record<string, unknown>;
  edits.hdr = { enabled: doc.enabled === true, headroom_stops: headroom(doc.headroom_stops) };
}
