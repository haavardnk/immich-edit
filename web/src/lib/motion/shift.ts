import { tokenMs } from '#lib/motion/tokens.ts';
import { cubicOut } from 'svelte/easing';
import { prefersReducedMotion } from 'svelte/motion';
import type { TransitionConfig } from 'svelte/transition';

export function shift(_node: Element, { y = 0 }: { y?: number } = {}): TransitionConfig {
  return {
    duration: prefersReducedMotion.current ? 0 : tokenMs('--transition-duration-base'),
    easing: cubicOut,
    css: (t, u) => `opacity: ${t}; translate: 0 ${u * y}px;`
  };
}
