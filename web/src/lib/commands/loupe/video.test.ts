import type { CommandTrigger } from '#lib/commands/types.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { playerHost } from '#lib/video/playerHost.svelte.ts';
import type { VideoSession } from '#lib/video/videoSession.svelte.ts';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { LOUPE_VIDEO_COMMANDS } from './video';

function trigger(key: string, shiftKey = false): CommandTrigger {
  return { key, code: key, shiftKey, repeat: false };
}

function command(id: string) {
  const found = LOUPE_VIDEO_COMMANDS.find((entry) => entry.id === id);
  if (!found) throw new Error(`no ${id}`);
  return found;
}

describe('loupe video commands', () => {
  const session = {
    togglePlay: vi.fn(),
    toggleMute: vi.fn(),
    seekBy: vi.fn()
  };
  let detach: () => void = () => undefined;

  beforeEach(() => {
    vi.clearAllMocks();
    browseView.loupeId = 'clip';
  });

  afterEach(() => {
    detach();
    browseView.loupeId = null;
  });

  function attach(): void {
    detach = playerHost.attach(session as unknown as VideoSession);
  }

  it('stay inactive while no player is attached', () => {
    for (const entry of LOUPE_VIDEO_COMMANDS) {
      expect(entry.active?.(trigger(' '))).toBe(false);
    }
    attach();
    for (const entry of LOUPE_VIDEO_COMMANDS) {
      expect(entry.active?.(trigger(' '))).toBe(true);
    }
    detach();
    expect(command('loupe.play').active?.(trigger('k'))).toBe(false);
  });

  it('stay inactive once the loupe closes', () => {
    attach();
    browseView.loupeId = null;
    expect(command('loupe.play').active?.(trigger('k'))).toBe(false);
  });

  it('toggle playback and mute on the attached player', () => {
    attach();
    command('loupe.playToggle').run(trigger(' '));
    command('loupe.play').run(trigger('k'));
    command('loupe.mute').run(trigger('m'));
    expect(session.togglePlay).toHaveBeenCalledTimes(2);
    expect(session.toggleMute).toHaveBeenCalledOnce();
  });

  it('seek five seconds by arrow and ignore any other key', () => {
    attach();
    const seek = command('loupe.seek');
    seek.run(trigger('ArrowLeft', true));
    seek.run(trigger('ArrowRight', true));
    seek.run(trigger('ArrowUp', true));
    seek.run();
    expect(session.seekBy.mock.calls).toEqual([[-5], [5]]);
  });
});
