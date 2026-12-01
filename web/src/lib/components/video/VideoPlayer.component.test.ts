import { layout, renderLayout, settle } from '#lib/testing/layoutParity.ts';
import { loadMediaChrome } from '#lib/video/mediaChrome.ts';
import { VideoSession } from '#lib/video/videoSession.svelte.ts';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import VideoPlayer from './VideoPlayer.svelte';

vi.mock('#lib/video/mediaChrome.ts', () => ({ loadMediaChrome: vi.fn() }));

let cleanup: (() => Promise<void>) | null = null;

function mouse(target: Element, type: 'pointermove' | 'pointerleave'): void {
  target.dispatchEvent(
    new PointerEvent(type, { bubbles: type === 'pointermove', pointerType: 'mouse' })
  );
}

function notice(): HTMLElement | null {
  return document.body.querySelector<HTMLElement>('[data-video-notice]');
}

beforeEach(() => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockReturnValue(undefined);
  vi.spyOn(HTMLMediaElement.prototype, 'load').mockReturnValue(undefined);
  Object.defineProperty(HTMLMediaElement.prototype, 'error', { configurable: true, value: null });
});

afterEach(async () => {
  await cleanup?.();
  cleanup = null;
  vi.restoreAllMocks();
  Reflect.deleteProperty(HTMLMediaElement.prototype, 'error');
});

describe('VideoPlayer', () => {
  it('explains a player that failed to download and retries the download', async () => {
    vi.mocked(loadMediaChrome)
      .mockRejectedValueOnce(new Error('offline'))
      .mockResolvedValueOnce(undefined);
    const session = new VideoSession({ idleMs: () => 3000, lockable: () => false });
    cleanup = renderLayout(
      layout('player', VideoPlayer, {
        assetId: 'v1',
        poster: '/poster.jpg',
        duration: 3000,
        alt: 'CLIP.MP4',
        session,
        touch: false
      })
    );
    await settle();

    expect(notice()?.textContent).toContain("The video player didn't load");
    notice()?.querySelector('button')?.click();
    await settle();

    expect(loadMediaChrome).toHaveBeenCalledTimes(2);
    expect(notice()).toBeNull();
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalled();
  });

  it('keeps the controls up when a mouse that never hovered the player leaves it', async () => {
    vi.mocked(loadMediaChrome).mockResolvedValue(undefined);
    const session = new VideoSession({ idleMs: () => 3000, lockable: () => false });
    cleanup = renderLayout(
      layout('player', VideoPlayer, {
        assetId: 'v1',
        poster: '/poster.jpg',
        duration: 3000,
        alt: 'CLIP.MP4',
        session,
        touch: true
      })
    );
    await settle();
    document.body.querySelector('video')?.dispatchEvent(new Event('play'));
    const player = document.body.querySelector('.video-player');
    if (!player) throw new Error('no player');

    mouse(player, 'pointerleave');
    expect(session.chromeHidden).toBe(false);

    mouse(player, 'pointermove');
    mouse(player, 'pointerleave');
    expect(session.chromeHidden).toBe(true);
  });
});
