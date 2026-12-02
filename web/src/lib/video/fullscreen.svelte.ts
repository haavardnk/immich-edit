type OrientationLock = {
  lock?: (orientation: 'landscape') => Promise<void>;
  unlock?: () => void;
};

function screenOrientation(): OrientationLock | null {
  if (typeof screen === 'undefined') return null;
  return (screen.orientation as OrientationLock | undefined) ?? null;
}

export class PlayerFullscreen {
  active = $state(false);
  #controller: HTMLElement | null = null;
  #native = false;
  #locked = false;
  #attempt = 0;

  constructor(private readonly lockable: () => boolean) {}

  get engaged(): boolean {
    if (this.#native) return true;
    return this.#controller !== null && document.fullscreenElement === this.#controller;
  }

  watch(controller: HTMLElement, video: HTMLVideoElement): () => void {
    const abort = new AbortController();
    const { signal } = abort;
    this.#controller = controller;
    const sync = (active: boolean): void => {
      if (active === this.active) return;
      this.active = active;
      if (active) this.#lock(video);
      else this.#unlock();
    };
    document.addEventListener(
      'fullscreenchange',
      () => sync(document.fullscreenElement === controller),
      { signal }
    );
    const native = (active: boolean): void => {
      this.#native = active;
      sync(active);
    };
    video.addEventListener('webkitbeginfullscreen', () => native(true), { signal });
    video.addEventListener('webkitendfullscreen', () => native(false), { signal });
    return () => {
      abort.abort();
      this.#controller = null;
      this.#native = false;
      sync(false);
    };
  }

  #lock(video: HTMLVideoElement): void {
    const orientation = screenOrientation();
    const lock = orientation?.lock;
    if (!lock || !this.lockable() || video.videoWidth <= video.videoHeight) return;
    const attempt = ++this.#attempt;
    this.#locked = true;
    void Promise.resolve()
      .then(() => lock.call(orientation, 'landscape'))
      .catch(() => {
        if (attempt === this.#attempt) this.#locked = false;
      });
  }

  #unlock(): void {
    this.#attempt += 1;
    if (!this.#locked) return;
    this.#locked = false;
    screenOrientation()?.unlock?.call(screen.orientation);
  }
}
