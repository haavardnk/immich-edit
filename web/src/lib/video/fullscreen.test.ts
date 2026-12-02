import { FakeDocument, FakeVideo, fakeController, flushPromises } from '#lib/testing/fakeMedia.ts';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PlayerFullscreen } from './fullscreen.svelte';

describe('PlayerFullscreen', () => {
  let doc: FakeDocument;
  let video: FakeVideo;
  let lockable: boolean;
  const controller = fakeController();
  const orientation = {
    lock: vi.fn((): Promise<void> => Promise.resolve()),
    unlock: vi.fn()
  };

  beforeEach(() => {
    doc = new FakeDocument();
    video = new FakeVideo();
    lockable = true;
    orientation.lock.mockReset().mockResolvedValue(undefined);
    orientation.unlock.mockReset();
    vi.stubGlobal('document', doc);
    vi.stubGlobal('screen', { orientation });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  function watch(): { fullscreen: PlayerFullscreen; unwatch: () => void } {
    const fullscreen = new PlayerFullscreen(() => lockable);
    return { fullscreen, unwatch: fullscreen.watch(controller, video.asElement()) };
  }

  it('follows the controller in and out of fullscreen and locks a wide video to landscape', async () => {
    const { fullscreen, unwatch } = watch();
    doc.enter(controller);
    expect(fullscreen.active).toBe(true);
    await flushPromises();
    expect(orientation.lock).toHaveBeenCalledWith('landscape');

    doc.exit();
    expect(fullscreen.active).toBe(false);
    expect(orientation.unlock).toHaveBeenCalledOnce();
    unwatch();
  });

  it('is engaged as soon as the document shows the controller fullscreen', () => {
    const { fullscreen, unwatch } = watch();
    doc.fullscreenElement = controller;
    expect(fullscreen.engaged).toBe(true);
    expect(fullscreen.active).toBe(false);
    doc.exit();
    expect(fullscreen.engaged).toBe(false);
    video.fire('webkitbeginfullscreen');
    expect(fullscreen.engaged).toBe(true);
    unwatch();
    expect(fullscreen.engaged).toBe(false);
  });

  it('ignores fullscreen on another element', () => {
    const { fullscreen, unwatch } = watch();
    doc.enter(fakeController());
    expect(fullscreen.active).toBe(false);
    expect(fullscreen.engaged).toBe(false);
    unwatch();
  });

  it('leaves the orientation alone when it may not lock or the video is not wide', async () => {
    lockable = false;
    const first = watch();
    doc.enter(controller);
    await flushPromises();
    doc.exit();
    first.unwatch();

    lockable = true;
    video.videoWidth = 1080;
    video.videoHeight = 1920;
    const second = watch();
    doc.enter(controller);
    await flushPromises();
    doc.exit();
    second.unwatch();

    expect(orientation.lock).not.toHaveBeenCalled();
    expect(orientation.unlock).not.toHaveBeenCalled();
  });

  it('does not unlock after the browser refused the lock', async () => {
    orientation.lock.mockRejectedValue(new Error('refused'));
    const { unwatch } = watch();
    doc.enter(controller);
    await flushPromises();
    doc.exit();
    expect(orientation.unlock).not.toHaveBeenCalled();
    unwatch();
  });

  it('follows the native iOS video fullscreen and ends it when unwatched', () => {
    const { fullscreen, unwatch } = watch();
    video.fire('webkitbeginfullscreen');
    expect(fullscreen.active).toBe(true);
    video.fire('webkitendfullscreen');
    expect(fullscreen.active).toBe(false);

    video.fire('webkitbeginfullscreen');
    unwatch();
    expect(fullscreen.active).toBe(false);
    doc.enter(controller);
    expect(fullscreen.active).toBe(false);
  });
});
