import type { Attachment } from 'svelte/attachments';

export function lockedAria(locked: boolean): Attachment<HTMLElement> {
  return (node) => {
    if (!locked) return;
    const lock = (): void => {
      if (node.getAttribute('aria-disabled') !== 'true') node.setAttribute('aria-disabled', 'true');
    };
    lock();
    const observer = new MutationObserver(lock);
    observer.observe(node, { attributes: true, attributeFilter: ['aria-disabled'] });
    return () => {
      observer.disconnect();
      node.setAttribute('aria-disabled', String(node.matches(':disabled')));
    };
  };
}
