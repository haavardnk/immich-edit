import { copiesFirst } from '#lib/import/card.ts';
import { importModule } from '#lib/import/module.svelte.ts';
import { on } from 'svelte/events';

function holdScreen(): () => void {
  let lock: WakeLockSentinel | null = null;
  let stopped = false;
  let asking = false;

  async function take(): Promise<void> {
    if (asking || document.visibilityState !== 'visible' || (lock && !lock.released)) return;
    asking = true;
    const taken = await navigator.wakeLock?.request('screen').catch(() => null);
    asking = false;
    if (stopped) void taken?.release();
    else lock = taken ?? null;
  }

  const release = on(document, 'visibilitychange', () => void take());
  void take();
  return () => {
    stopped = true;
    release();
    void lock?.release();
  };
}

export function keepCopying(): void {
  const copying = $derived(importModule.copying.some((run) => run.state === 'copying'));
  const moving = $derived(
    (importModule.opening && copiesFirst()) || importModule.copying.some((run) => run.moving)
  );

  $effect(() => {
    if (moving) return holdScreen();
  });

  $effect(() => {
    if (!copying) return;
    const wake = (): void => {
      if (document.visibilityState === 'visible') importModule.wake();
    };
    const stop = [on(document, 'visibilitychange', wake), on(window, 'online', wake)];
    return () => stop.forEach((end) => end());
  });
}
