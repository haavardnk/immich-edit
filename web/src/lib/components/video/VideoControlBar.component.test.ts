import { layout, layoutControls, type ControlRef } from '#lib/testing/layoutParity.ts';
import { loadMediaChrome } from '#lib/video/mediaChrome.ts';
import { VideoSession } from '#lib/video/videoSession.svelte.ts';
import { beforeAll, describe, expect, it } from 'vitest';
import VideoControlBar from './VideoControlBar.svelte';

const session = new VideoSession({ idleMs: () => 3000, lockable: () => false });

const button = (name: string): ControlRef => ({ role: 'button', name });

beforeAll(loadMediaChrome);

describe('VideoControlBar layout parity', () => {
  it('gives desktop and touch the same buttons', async () => {
    const found = await layoutControls([
      layout('desktop', VideoControlBar, { session, hidden: false, touch: false }),
      layout('touch', VideoControlBar, { session, hidden: false, touch: true })
    ]);

    expect(found.touch).toEqual([
      button('enter fullscreen mode'),
      button('mute'),
      button('pause'),
      button('playback time')
    ]);
    expect(found.desktop).toEqual(found.touch);
  });
});
