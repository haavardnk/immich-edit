import type { VideoSession } from '#lib/video/videoSession.svelte.ts';

class PlayerHost {
  current = $state.raw<VideoSession | null>(null);

  attach(session: VideoSession): () => void {
    this.current = session;
    return () => {
      if (this.current === session) this.current = null;
    };
  }

  get chromeHidden(): boolean {
    return this.current?.chromeHidden ?? false;
  }
}

export const playerHost = new PlayerHost();
