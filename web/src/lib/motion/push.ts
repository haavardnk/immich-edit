import { cssToken, tokenMs } from '#lib/motion/tokens.ts';
import { flushSync } from 'svelte';
import { prefersReducedMotion } from 'svelte/motion';

export type PushDirection = 'forward' | 'back';

const running = new WeakMap<HTMLElement, () => void>();

function ghost(page: HTMLElement): HTMLElement | null {
  const copy = page.cloneNode(true);
  if (!(copy instanceof HTMLElement)) return null;
  for (const node of copy.querySelectorAll('[id]')) node.removeAttribute('id');
  copy.inert = true;
  copy.setAttribute('aria-hidden', 'true');
  copy.dataset.pushGhost = '';
  copy.style.position = 'absolute';
  copy.style.inset = '0 0 auto 0';
  copy.style.pointerEvents = 'none';
  return copy;
}

export function push(pane: HTMLElement | null, direction: PushDirection, update: () => void): void {
  if (pane) running.get(pane)?.();
  const page = pane?.firstElementChild;
  if (!pane || !(page instanceof HTMLElement) || prefersReducedMotion.current) {
    update();
    return;
  }
  const from = pane.offsetHeight;
  const old = ghost(page);
  if (!old) {
    update();
    return;
  }
  flushSync(update);
  const next = pane.firstElementChild;
  if (!(next instanceof HTMLElement) || next === page) return;
  const to = pane.offsetHeight;
  pane.append(old);
  pane.style.overflow = 'hidden';
  const timing: KeyframeAnimationOptions = {
    duration: tokenMs('--transition-duration-base'),
    easing: cssToken('--ease-standard') || 'ease-out',
    fill: 'forwards'
  };
  const sign = direction === 'forward' ? 1 : -1;
  const motions = [
    pane.animate([{ height: `${from}px` }, { height: `${to}px` }], timing),
    next.animate([{ translate: `${sign * 100}% 0` }, { translate: '0 0' }], timing),
    old.animate([{ translate: '0 0' }, { translate: `${-sign * 100}% 0` }], timing)
  ];
  const settle = (): void => {
    for (const motion of motions) motion.cancel();
    old.remove();
    pane.style.overflow = '';
    running.delete(pane);
  };
  running.set(pane, settle);
  void Promise.allSettled(motions.map((motion) => motion.finished)).then(() => {
    if (running.get(pane) === settle) settle();
  });
}
