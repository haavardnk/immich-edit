import { afterEach, describe, expect, it, vi } from 'vitest';
import { HdrFilesStore, SCAN_POLL_MS } from './hdrFiles.svelte';

vi.mock('#lib/api/hdrFiles.ts', () => ({ listHdrFiles: vi.fn() }));

afterEach(() => {
  vi.useRealTimers();
});

describe('HdrFilesStore', () => {
  it('loads once and follows a running scan until it ends', async () => {
    vi.useFakeTimers();
    const list = vi
      .fn()
      .mockResolvedValueOnce({ ids: ['a'], scanning: true })
      .mockResolvedValueOnce({ ids: ['a', 'b'], scanning: false });
    const store = new HdrFilesStore(list);
    await Promise.all([store.loadOnce(), store.loadOnce()]);
    expect(list).toHaveBeenCalledTimes(1);
    expect(store.has('a')).toBe(true);
    expect(store.has('b')).toBe(false);
    await vi.advanceTimersByTimeAsync(SCAN_POLL_MS);
    expect(store.has('b')).toBe(true);
    await vi.advanceTimersByTimeAsync(SCAN_POLL_MS * 3);
    expect(list).toHaveBeenCalledTimes(2);
    await store.loadOnce();
    expect(list).toHaveBeenCalledTimes(2);
  });

  it('keeps nothing when the list fails', async () => {
    const store = new HdrFilesStore(vi.fn().mockRejectedValue(new Error('down')));
    await store.loadOnce();
    expect(store.has('a')).toBe(false);
  });
});
