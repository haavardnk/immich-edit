import { BLANK_IMAGE, lateThumb } from '#lib/browse/lateThumb.ts';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const THUMB = 'http://localhost/api/assets/a/thumbnail';
const OTHER = 'http://localhost/api/assets/b/thumbnail';

let image: HTMLImageElement;
let stop: () => void;

function fail(): void {
  image.dispatchEvent(new Event('error'));
}

beforeEach(() => {
  vi.useFakeTimers();
  image = document.createElement('img');
  image.src = THUMB;
  stop = lateThumb(image);
});

afterEach(() => {
  stop();
  vi.useRealTimers();
});

describe('lateThumb', () => {
  it('hides a missing thumbnail and asks for it again', () => {
    fail();
    expect(image.src).toBe(BLANK_IMAGE);
    vi.advanceTimersByTime(2_000);
    expect(image.src).toBe(THUMB);
  });

  it('gives up after a minute', () => {
    for (let tries = 0; tries < 6; tries += 1) {
      fail();
      vi.advanceTimersByTime(30_000);
    }
    expect(image.src).toBe(BLANK_IMAGE);
  });

  it('leaves a photo that has moved into the tile alone', () => {
    fail();
    image.src = OTHER;
    vi.advanceTimersByTime(60_000);
    expect(image.src).toBe(OTHER);
  });

  it('stops with the tile', () => {
    fail();
    stop();
    vi.advanceTimersByTime(60_000);
    expect(image.src).toBe(BLANK_IMAGE);
  });
});
