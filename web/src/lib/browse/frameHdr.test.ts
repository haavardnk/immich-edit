import type { FrameHdr } from '#lib/types/preview.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const screen = vi.hoisted(() => ({ shows: true }));

vi.mock('#lib/device/hdrDisplay.svelte.ts', () => ({ hdrDisplay: screen }));

import { FrameHdrStore } from './frameHdr.svelte';

const HDR_FRAME: FrameHdr = {
  source: { kind: 'gain_map', headroom_stops: 2.6 },
  enabled: true,
  headroom_stops: 2.6,
  frame: true
};

const SDR_FRAME: FrameHdr = { ...HDR_FRAME, frame: false };

function storeWith(frames: Record<string, FrameHdr | null>) {
  const read = vi.fn((_assetId: string, src: string) => Promise.resolve(frames[src] ?? null));
  return { store: new FrameHdrStore(read), read };
}

describe('FrameHdrStore', () => {
  beforeEach(() => {
    screen.shows = true;
  });

  it('shows hdr only while the hdr frame of that photo is on screen', async () => {
    const { store } = storeWith({ '/hdr': HDR_FRAME });
    store.learn('a', '/hdr');
    await vi.waitFor(() => expect(store.facts('a')).toEqual(HDR_FRAME));
    expect(store.showsHdr('a')).toBe(false);
    store.show('a', '/hdr');
    expect(store.showsHdr('a')).toBe(true);
    store.show('a', null);
    expect(store.showsHdr('a')).toBe(false);
  });

  it('keeps the photo facts but no badge for an sdr frame of an hdr file', async () => {
    const { store } = storeWith({ '/sdr': SDR_FRAME });
    store.learn('a', '/sdr');
    store.show('a', '/sdr');
    await vi.waitFor(() => expect(store.facts('a')).toEqual(SDR_FRAME));
    expect(store.showsHdr('a')).toBe(false);
    expect(store.rendersHdr('a')).toBe(true);
  });

  it('shows no hdr on a screen that cannot', async () => {
    const { store } = storeWith({ '/hdr': HDR_FRAME });
    screen.shows = false;
    store.learn('a', '/hdr');
    store.show('a', '/hdr');
    await vi.waitFor(() => expect(store.facts('a')).toEqual(HDR_FRAME));
    expect(store.showsHdr('a')).toBe(false);
    expect(store.rendersHdr('a')).toBe(false);
  });

  it('reads each frame once', async () => {
    const { store, read } = storeWith({ '/hdr': HDR_FRAME });
    store.learn('a', '/hdr');
    store.learn('a', '/hdr');
    await vi.waitFor(() => expect(store.facts('a')).toEqual(HDR_FRAME));
    store.learn('b', '/hdr');
    expect(read).toHaveBeenCalledTimes(1);
    expect(store.facts('b')).toEqual(HDR_FRAME);
  });

  it('shows no hdr when the read fails', async () => {
    const store = new FrameHdrStore(() => Promise.reject(new Error('offline')));
    store.learn('a', '/hdr');
    store.show('a', '/hdr');
    await Promise.resolve();
    expect(store.facts('a')).toBeNull();
    expect(store.showsHdr('a')).toBe(false);
  });
});
