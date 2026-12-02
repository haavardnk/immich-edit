import { ControlsIdle } from '#lib/video/controlsIdle.svelte.ts';
import { PlayerFullscreen } from '#lib/video/fullscreen.svelte.ts';

const STALL_MS = 300;
const HAVE_CURRENT_DATA = 2;
const SETTLED = ['loadeddata', 'canplay', 'playing'] as const;

export type PlayerElements = { controller: HTMLElement; video: HTMLVideoElement };

export type VideoSessionSpec = { idleMs: () => number; lockable: () => boolean };

function blocked(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'NotAllowedError';
}

export class VideoSession {
  paused = $state(true);
  muted = $state(false);
  ready = $state(false);
  failed = $state(false);
  stalled = $state(false);
  readonly controls: ControlsIdle;
  readonly fullscreen: PlayerFullscreen;
  #elements: PlayerElements | null = null;
  #stall: ReturnType<typeof setTimeout> | null = null;

  constructor(spec: VideoSessionSpec) {
    this.controls = new ControlsIdle(spec.idleMs);
    this.fullscreen = new PlayerFullscreen(spec.lockable);
  }

  get chromeHidden(): boolean {
    return !this.paused && this.controls.idle;
  }

  bind(elements: PlayerElements): () => void {
    const { controller, video } = elements;
    this.#elements = elements;
    const abort = new AbortController();
    const on = (type: string, listener: () => void): void =>
      video.addEventListener(type, listener, { signal: abort.signal });
    on('play', () => {
      this.paused = false;
      this.controls.wake();
    });
    on('pause', () => {
      this.paused = true;
      this.controls.hold();
    });
    on('volumechange', () => (this.muted = video.muted));
    on('waiting', () => this.#stallSoon());
    for (const type of SETTLED) on(type, () => this.#settle());
    on('loadeddata', () => (this.ready = true));
    on('error', () => {
      this.failed = true;
      this.#settle();
    });
    const unwatch = this.fullscreen.watch(controller, video);
    this.paused = video.paused;
    this.muted = video.muted;
    this.ready = video.readyState >= HAVE_CURRENT_DATA;
    this.failed = video.error !== null;
    this.#autoplay(video);
    return () => {
      abort.abort();
      unwatch();
      this.#settle();
      this.controls.dispose();
      this.#elements = null;
      video.pause();
      video.removeAttribute('src');
      video.load();
    };
  }

  togglePlay(): void {
    const video = this.#elements?.video;
    if (!video) return;
    if (video.paused) void video.play().catch(() => undefined);
    else video.pause();
  }

  toggleMute(): void {
    const video = this.#elements?.video;
    if (!video) return;
    video.muted = !video.muted;
    this.controls.wake();
  }

  seekBy(seconds: number): void {
    const video = this.#elements?.video;
    if (!video) return;
    const end = Number.isFinite(video.duration) ? video.duration : Infinity;
    video.currentTime = Math.min(end, Math.max(0, video.currentTime + seconds));
    this.controls.wake();
  }

  toggleFullscreen(): void {
    const controller = this.#elements?.controller;
    if (!controller) return;
    const type = this.fullscreen.engaged
      ? 'mediaexitfullscreenrequest'
      : 'mediaenterfullscreenrequest';
    controller.dispatchEvent(new CustomEvent(type, { bubbles: true, composed: true }));
  }

  retry(): void {
    const video = this.#elements?.video;
    if (!video) return;
    this.failed = false;
    this.ready = false;
    video.load();
    this.#autoplay(video);
  }

  #autoplay(video: HTMLVideoElement): void {
    this.#stallSoon();
    void video
      .play()
      .catch((error: unknown) => {
        if (!blocked(error) || video.muted) throw error;
        video.muted = true;
        return video.play();
      })
      .catch(() => this.#settle());
  }

  #stallSoon(): void {
    if (this.#stall !== null) return;
    this.#stall = setTimeout(() => {
      this.#stall = null;
      this.stalled = true;
    }, STALL_MS);
  }

  #settle(): void {
    if (this.#stall !== null) clearTimeout(this.#stall);
    this.#stall = null;
    this.stalled = false;
  }
}
