import { getFrameHdr } from '#lib/api/preview.ts';
import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';
import type { FrameHdr } from '#lib/types/preview.ts';
import { SvelteMap } from 'svelte/reactivity';

const KEPT = 64;

export class FrameHdrStore {
  private readonly bySrc = new SvelteMap<string, FrameHdr | null>();
  private readonly byAsset = new SvelteMap<string, FrameHdr | null>();
  private readonly shown = new SvelteMap<string, string>();
  private readonly reading = new Set<string>();

  constructor(
    private readonly read: (assetId: string, src: string) => Promise<FrameHdr | null> = getFrameHdr
  ) {}

  learn(assetId: string, src: string): void {
    if (this.bySrc.has(src)) {
      this.byAsset.set(assetId, this.bySrc.get(src) ?? null);
      return;
    }
    if (this.reading.has(src)) return;
    this.reading.add(src);
    this.read(assetId, src)
      .then((hdr) => this.keep(assetId, src, hdr))
      .catch(() => {})
      .finally(() => this.reading.delete(src));
  }

  show(assetId: string, src: string | null): void {
    if (src === null) this.shown.delete(assetId);
    else this.shown.set(assetId, src);
  }

  facts(assetId: string): FrameHdr | null {
    return this.byAsset.get(assetId) ?? null;
  }

  showsHdr(assetId: string): boolean {
    const src = this.shown.get(assetId);
    return hdrDisplay.shows && src !== undefined && this.bySrc.get(src)?.frame === true;
  }

  rendersHdr(assetId: string): boolean {
    return hdrDisplay.shows && this.facts(assetId)?.enabled === true;
  }

  private keep(assetId: string, src: string, hdr: FrameHdr | null): void {
    this.bySrc.set(src, hdr);
    this.byAsset.set(assetId, hdr);
    for (const old of this.bySrc.keys()) {
      if (this.bySrc.size <= KEPT) break;
      this.bySrc.delete(old);
    }
  }
}

export const frameHdr = new FrameHdrStore();
