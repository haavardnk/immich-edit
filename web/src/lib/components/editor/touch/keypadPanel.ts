import { gestures } from '#lib/gestures/gestures.ts';
import { panRecognizer } from '#lib/gestures/pan.ts';
import type { Attachment } from 'svelte/attachments';

const SWIPE_CANCEL = 48;

export const KEYPAD_PANEL =
  'shrink-0 border-t border-hairline bg-editor-chrome px-3 pt-2 pb-(--tab-bar-pad)';

export function keepFocus(e: PointerEvent): void {
  e.preventDefault();
}

export function keypadDismiss(
  close: (apply: boolean) => void,
  inside: (target: Node) => boolean = () => false
): Attachment<HTMLElement> {
  const swipe = gestures({
    recognizers: [
      panRecognizer({
        lockAxis: true,
        end: (pan) => {
          if (pan.axis === 'y' && pan.dy > SWIPE_CANCEL) close(false);
        }
      })
    ]
  });
  return (element) => {
    const outside = (e: PointerEvent): void => {
      if (!(e.target instanceof Node) || element.contains(e.target) || inside(e.target)) return;
      close(true);
    };
    window.addEventListener('pointerdown', outside, { capture: true });
    const release = swipe(element);
    return () => {
      window.removeEventListener('pointerdown', outside, { capture: true });
      release?.();
    };
  };
}
