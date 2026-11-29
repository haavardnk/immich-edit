import { layout } from '#lib/device/layout.svelte.ts';
import type { Attachment } from 'svelte/attachments';

const SPLIT_ATTRIBUTE = 'data-split';

function overflows(bar: HTMLElement): boolean {
  const split = bar.hasAttribute(SPLIT_ATTRIBUTE);
  if (split) bar.removeAttribute(SPLIT_ATTRIBUTE);
  const overflow = bar.scrollWidth > bar.clientWidth;
  if (split) bar.setAttribute(SPLIT_ATTRIBUTE, '');
  return overflow;
}

export class SelectionSplit {
  #overflow = $state(false);

  get split(): boolean {
    return (layout.phone && !layout.landscape) || this.#overflow;
  }

  measure: Attachment<HTMLElement> = (bar) => {
    const check = () => (this.#overflow = overflows(bar));
    const resize = new ResizeObserver(check);
    const content = new MutationObserver(check);
    resize.observe(bar);
    content.observe(bar, { childList: true, characterData: true, subtree: true });
    return () => {
      resize.disconnect();
      content.disconnect();
    };
  };
}
