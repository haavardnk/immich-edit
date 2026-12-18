import {
  LAYOUT_CHOICE_LABELS,
  type LayoutChoice,
  type LayoutMode
} from '#lib/device/layoutRules.ts';
import type { GridHdr } from '#lib/device/hdrDisplay.svelte.ts';

export interface HdrSupport {
  screen: boolean;
  browser: boolean;
  limits: boolean;
}

export function layoutHint(choice: LayoutChoice, mode: LayoutMode): string | null {
  return choice === 'auto' ? `${LAYOUT_CHOICE_LABELS[mode]} on this screen` : null;
}

export function gridHdrHint(choice: GridHdr, support: HdrSupport): string | null {
  if (choice === 'off') return null;
  if (!support.screen) return 'This screen shows SDR';
  if (!support.browser) return 'This browser shows SDR';
  if (choice === 'limited' && !support.limits)
    return 'This browser cannot limit HDR, so the grid shows SDR';
  return null;
}
