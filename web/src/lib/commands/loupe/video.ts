import { loupeCommand } from '#lib/commands/loupe/context.ts';
import type { Command } from '#lib/commands/types.ts';
import { playerHost } from '#lib/video/playerHost.svelte.ts';

const SEEK_SECONDS: Record<string, number> = { ArrowLeft: -5, ArrowRight: 5 };

type VideoSpec = Pick<Command, 'id' | 'bind' | 'run'>;

function videoCommand(spec: VideoSpec): Command {
  return loupeCommand({ ...spec, contexts: ['loupe'], active: () => playerHost.current !== null });
}

export const LOUPE_VIDEO_COMMANDS: readonly Command[] = [
  videoCommand({
    id: 'loupe.playToggle',
    bind: 'zoomToggle',
    run: () => playerHost.current?.togglePlay()
  }),
  videoCommand({
    id: 'loupe.play',
    bind: 'videoPlay',
    run: () => playerHost.current?.togglePlay()
  }),
  videoCommand({
    id: 'loupe.mute',
    bind: 'videoMute',
    run: () => playerHost.current?.toggleMute()
  }),
  videoCommand({
    id: 'loupe.seek',
    bind: 'zoomPan',
    run: (trigger) => {
      const seconds = trigger ? SEEK_SECONDS[trigger.key] : undefined;
      if (seconds !== undefined) playerHost.current?.seekBy(seconds);
    }
  })
];
