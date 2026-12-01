import { surfaceReady } from '#lib/utils/previewSurface.ts';
import { describe, expect, it, vi } from 'vitest';

function image(edge: number, decodes: Array<() => Promise<void>>): HTMLImageElement {
  const img = document.createElement('img');
  let natural = edge;
  Object.defineProperty(img, 'naturalWidth', { get: () => natural, configurable: true });
  Object.defineProperty(img, 'naturalHeight', { get: () => natural, configurable: true });
  img.decode = vi.fn(async () => {
    await (decodes.shift() ?? (() => Promise.resolve()))();
    natural = 300;
  });
  return img;
}

function canvas(width: number, height: number): HTMLCanvasElement {
  const el = document.createElement('canvas');
  el.width = width;
  el.height = height;
  return el;
}

const swapped = () => Promise.reject(new DOMException('swapped', 'EncodingError'));

describe('surfaceReady', () => {
  it('returns a decoded image without waiting', async () => {
    const img = image(300, []);
    await expect(surfaceReady(() => img)).resolves.toBe(img);
    expect(img.decode).not.toHaveBeenCalled();
  });

  it('waits for an image that is loading a new source', async () => {
    let finish = (): void => {};
    const img = image(0, [() => new Promise<void>((done) => (finish = done))]);
    let settled = false;
    const ready = surfaceReady(() => img).then((surface) => {
      settled = true;
      return surface;
    });
    await Promise.resolve();
    expect(settled).toBe(false);
    finish();
    await expect(ready).resolves.toBe(img);
  });

  it('decodes again when the source changes mid-decode', async () => {
    const img = image(0, [swapped]);
    await expect(surfaceReady(() => img)).resolves.toBe(img);
    expect(img.decode).toHaveBeenCalledTimes(2);
  });

  it('gives up on an image that never decodes', async () => {
    const img = image(0, [swapped, swapped, swapped]);
    await expect(surfaceReady(() => img)).resolves.toBeNull();
    expect(img.decode).toHaveBeenCalledTimes(3);
  });

  it('returns the surface that replaced the image while it decoded', async () => {
    const next = canvas(300, 200);
    let current: HTMLImageElement | HTMLCanvasElement = image(0, [
      () => {
        current = next;
        return swapped();
      }
    ]);
    await expect(surfaceReady(() => current)).resolves.toBe(next);
  });

  it('reads a canvas by its size', async () => {
    const empty = canvas(0, 0);
    await expect(surfaceReady(() => empty)).resolves.toBeNull();
    const drawn = canvas(300, 200);
    await expect(surfaceReady(() => drawn)).resolves.toBe(drawn);
    await expect(surfaceReady(() => null)).resolves.toBeNull();
  });
});
