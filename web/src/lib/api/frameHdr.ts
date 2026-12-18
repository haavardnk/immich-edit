import type { SourceHdrKind } from '#lib/types/edits.ts';
import type { FrameHdr } from '#lib/types/preview.ts';

export const FRAME_HDR_HEADER = 'x-hdr';

const KINDS: readonly SourceHdrKind[] = ['gain_map', 'pq', 'hlg'];

function finite(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value);
}

function sourceOf(value: unknown): FrameHdr['source'] | undefined {
  if (value === null) return null;
  if (typeof value !== 'object') return undefined;
  const { kind, headroom_stops } = value as Record<string, unknown>;
  if (!KINDS.includes(kind as SourceHdrKind) || !finite(headroom_stops)) return undefined;
  return { kind: kind as SourceHdrKind, headroom_stops };
}

export function frameHdrOf(value: unknown): FrameHdr | null {
  if (typeof value !== 'object' || value === null) return null;
  const { source: raw, enabled, headroom_stops, frame } = value as Record<string, unknown>;
  const source = sourceOf(raw);
  if (source === undefined || typeof enabled !== 'boolean' || typeof frame !== 'boolean') {
    return null;
  }
  if (!finite(headroom_stops)) return null;
  return { source, enabled, headroom_stops, frame };
}

export function parseFrameHdr(header: string | null): FrameHdr | null {
  if (!header) return null;
  try {
    return frameHdrOf(JSON.parse(header));
  } catch {
    return null;
  }
}
