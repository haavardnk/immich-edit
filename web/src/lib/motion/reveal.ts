import { tokenMs } from '#lib/motion/tokens.ts';
import { cubicOut } from 'svelte/easing';
import { prefersReducedMotion } from 'svelte/motion';
import { fade, slide, type TransitionConfig } from 'svelte/transition';

function baseMs(): number {
  return prefersReducedMotion.current ? 0 : tokenMs('--transition-duration-base');
}

export function reveal(node: Element, { axis = 'y' }: { axis?: 'x' | 'y' } = {}): TransitionConfig {
  return slide(node, { axis, duration: baseMs(), easing: cubicOut });
}

export function appear(node: Element): TransitionConfig {
  return fade(node, { duration: baseMs(), easing: cubicOut });
}
