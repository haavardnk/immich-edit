import { FakeDocument, FakeVideo, fakeController } from '#lib/testing/fakeMedia.ts';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { VideoSession } from './videoSession.svelte';

describe('VideoSession', () => {
  let video: FakeVideo;
  let session: VideoSession;
  let unbind: (() => void) | null;
  const controller = fakeController();

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal('document', new FakeDocument());
    video = new FakeVideo();
    session = new VideoSession({ idleMs: () => 2_000, lockable: () => false });
    unbind = null;
  });

  afterEach(() => {
    unbind?.();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  async function bind(): Promise<void> {
    unbind = session.bind({ controller, video: video.asElement() });
    await vi.advanceTimersByTimeAsync(0);
  }

  it('autoplays on bind and hides the chrome once the controls go idle', async () => {
    await bind();
    expect(video.play).toHaveBeenCalledOnce();
    expect(session.paused).toBe(false);
    expect(session.chromeHidden).toBe(false);
    vi.advanceTimersByTime(2_000);
    expect(session.chromeHidden).toBe(true);

    video.pause();
    expect(session.paused).toBe(true);
    expect(session.chromeHidden).toBe(false);
  });

  it('is ready at once for a video that loaded before the bind', async () => {
    video.readyState = 2;
    await bind();
    expect(session.ready).toBe(true);
  });

  it('becomes ready when the first frame loads', async () => {
    await bind();
    expect(session.ready).toBe(false);
    video.fire('loadeddata');
    expect(session.ready).toBe(true);
  });

  it('retries a blocked autoplay muted', async () => {
    video.refusals = [new DOMException('blocked', 'NotAllowedError')];
    await bind();
    expect(video.play).toHaveBeenCalledTimes(2);
    expect(video.muted).toBe(true);
    expect(session.paused).toBe(false);
  });

  it('stays paused without a spinner when playback fails for another reason', async () => {
    video.refusals = [new Error('decode')];
    await bind();
    vi.advanceTimersByTime(1_000);
    expect(video.play).toHaveBeenCalledOnce();
    expect(video.muted).toBe(false);
    expect(session.paused).toBe(true);
    expect(session.stalled).toBe(false);
  });

  it('shows a stall only after a short wait and clears it when playback resumes', async () => {
    await bind();
    video.fire('playing');
    video.fire('waiting');
    vi.advanceTimersByTime(299);
    expect(session.stalled).toBe(false);
    vi.advanceTimersByTime(1);
    expect(session.stalled).toBe(true);
    video.fire('playing');
    expect(session.stalled).toBe(false);
  });

  it('reports a failed video and retries by reloading it', async () => {
    await bind();
    video.fire('error');
    expect(session.failed).toBe(true);

    session.retry();
    await vi.advanceTimersByTimeAsync(0);
    expect(session.failed).toBe(false);
    expect(session.ready).toBe(false);
    expect(video.load).toHaveBeenCalledOnce();
    expect(video.play).toHaveBeenCalledTimes(2);
  });

  it('toggles playback and mute and seeks within the video', async () => {
    await bind();
    session.togglePlay();
    expect(video.paused).toBe(true);
    session.togglePlay();
    expect(video.paused).toBe(false);

    session.toggleMute();
    video.fire('volumechange');
    expect(session.muted).toBe(true);

    video.currentTime = 3;
    session.seekBy(-5);
    expect(video.currentTime).toBe(0);
    session.seekBy(20);
    expect(video.currentTime).toBe(10);
  });

  it('asks the controller to enter fullscreen', async () => {
    const requests: string[] = [];
    controller.addEventListener('mediaenterfullscreenrequest', (e) => requests.push(e.type));
    await bind();
    session.toggleFullscreen();
    expect(requests).toEqual(['mediaenterfullscreenrequest']);
  });

  it('toggles from the document before its fullscreenchange arrives', async () => {
    const doc = document as unknown as FakeDocument;
    const requests: string[] = [];
    for (const type of ['mediaenterfullscreenrequest', 'mediaexitfullscreenrequest']) {
      controller.addEventListener(type, (e) => requests.push(e.type));
    }
    await bind();
    doc.fullscreenElement = controller;
    session.toggleFullscreen();
    doc.enter(controller);
    doc.fullscreenElement = null;
    session.toggleFullscreen();
    expect(requests).toEqual(['mediaexitfullscreenrequest', 'mediaenterfullscreenrequest']);
  });

  it('stops and unloads the video on unbind and then ignores commands', async () => {
    await bind();
    unbind?.();
    unbind = null;
    expect(video.paused).toBe(true);
    expect(video.removeAttribute).toHaveBeenCalledWith('src');
    expect(video.load).toHaveBeenCalledOnce();

    session.togglePlay();
    session.seekBy(5);
    expect(video.play).toHaveBeenCalledOnce();
    expect(video.currentTime).toBe(0);
  });
});
