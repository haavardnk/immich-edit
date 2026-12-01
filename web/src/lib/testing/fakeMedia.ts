import { vi } from 'vitest';

export class FakeVideo extends EventTarget {
  paused = true;
  muted = false;
  readyState = 0;
  error: MediaError | null = null;
  currentTime = 0;
  duration = 10;
  videoWidth = 1920;
  videoHeight = 1080;
  refusals: unknown[] = [];

  play = vi.fn((): Promise<void> => {
    const refusal = this.refusals.shift();
    if (refusal !== undefined) return Promise.reject(refusal);
    this.paused = false;
    this.dispatchEvent(new Event('play'));
    return Promise.resolve();
  });

  pause = vi.fn((): void => {
    if (this.paused) return;
    this.paused = true;
    this.dispatchEvent(new Event('pause'));
  });

  load = vi.fn();
  removeAttribute = vi.fn();

  fire(type: string): void {
    this.dispatchEvent(new Event(type));
  }

  asElement(): HTMLVideoElement {
    return this as unknown as HTMLVideoElement;
  }
}

export class FakeDocument extends EventTarget {
  fullscreenElement: unknown = null;

  enter(element: unknown): void {
    this.fullscreenElement = element;
    this.dispatchEvent(new Event('fullscreenchange'));
  }

  exit(): void {
    this.fullscreenElement = null;
    this.dispatchEvent(new Event('fullscreenchange'));
  }
}

export function fakeController(): HTMLElement & EventTarget {
  return new EventTarget() as unknown as HTMLElement;
}

export function flushPromises(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve));
}
