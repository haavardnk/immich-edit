import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({ push: vi.fn(), fail: vi.fn() }));

vi.mock('#lib/stores/toasts.svelte.ts', () => ({ toasts: { push: h.push, fail: h.fail } }));

import { copyText } from '#lib/utils/copyText.ts';

const writeText = vi.fn<(text: string) => Promise<void>>();

beforeEach(() => {
  h.push.mockClear();
  h.fail.mockClear();
  writeText.mockReset();
  vi.stubGlobal('navigator', { clipboard: { writeText } });
});

afterEach(() => vi.unstubAllGlobals());

describe('copyText', () => {
  it('copies the text and confirms it', async () => {
    writeText.mockResolvedValue();
    await copyText('/library/2026/IMG_4120.ARW', 'file path');
    expect(writeText).toHaveBeenCalledWith('/library/2026/IMG_4120.ARW');
    expect(h.push).toHaveBeenCalledWith('success', 'Copied the file path');
  });

  it('reports a refused clipboard', async () => {
    const denied = new Error('denied');
    writeText.mockRejectedValue(denied);
    await copyText('/a', 'file path');
    expect(h.fail).toHaveBeenCalledWith('Could not copy the file path', denied);
    expect(h.push).not.toHaveBeenCalled();
  });
});
