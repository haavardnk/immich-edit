import { clampHeadroom, hdrIsDefault, type Edits, type HdrEdits } from '#lib/types/edits.ts';

export function encodeHdr(edits: Edits, ops: Record<string, unknown>): void {
  if (hdrIsDefault(edits.hdr)) return;
  const doc: HdrEdits = {};
  if (edits.hdr.enabled !== undefined) doc.enabled = edits.hdr.enabled;
  if (edits.hdr.headroom_stops !== undefined) doc.headroom_stops = edits.hdr.headroom_stops;
  ops.hdr = doc;
}

function headroom(value: unknown): number | undefined {
  if (typeof value !== 'number' || !Number.isFinite(value)) return undefined;
  return clampHeadroom(value);
}

export function decodeHdr(ops: Record<string, unknown>, edits: Edits): void {
  const raw = ops.hdr;
  if (!raw || typeof raw !== 'object') return;
  const doc = raw as Record<string, unknown>;
  const hdr: HdrEdits = {};
  if (typeof doc.enabled === 'boolean') hdr.enabled = doc.enabled;
  const stops = headroom(doc.headroom_stops);
  if (stops !== undefined) hdr.headroom_stops = stops;
  edits.hdr = hdr;
}
