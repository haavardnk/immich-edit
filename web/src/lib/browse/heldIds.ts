import type { SearchWindow, WindowReach } from '#lib/types/search.ts';
import { chunked } from '#lib/utils/chunked.ts';

export const PROBE_REACH: WindowReach = { before: 0, after: 0 };

const PROBES_AT_ONCE = 4;

async function holds(probe: (id: string) => Promise<SearchWindow>, id: string): Promise<boolean> {
  try {
    const window = await probe(id);
    return Array.isArray(window.items) && window.items.some((asset) => asset.id === id);
  } catch {
    return false;
  }
}

export async function heldIds(
  ids: readonly string[],
  probe: (id: string) => Promise<SearchWindow>
): Promise<Set<string>> {
  const held = new Set<string>();
  for (const chunk of chunked(ids, PROBES_AT_ONCE)) {
    const found = await Promise.all(chunk.map((id) => holds(probe, id)));
    chunk.forEach((id, at) => {
      if (found[at]) held.add(id);
    });
  }
  return held;
}
