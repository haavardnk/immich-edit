import { afterEach, describe, expect, it, vi } from 'vitest';

const reduced = vi.hoisted(() => ({ current: false }));
vi.mock('svelte/motion', () => ({ prefersReducedMotion: reduced }));

const { push } = await import('#lib/motion/push.ts');

function paneWith(text: string): HTMLElement {
  const pane = document.createElement('div');
  pane.append(page(text));
  document.body.append(pane);
  return pane;
}

function page(text: string): HTMLElement {
  const element = document.createElement('div');
  element.textContent = text;
  return element;
}

const nativeAnimate = Element.prototype.animate;

afterEach(() => {
  reduced.current = false;
  Element.prototype.animate = nativeAnimate;
  document.body.replaceChildren();
});

describe('push', () => {
  it('slides a still copy of the old page out beside the new one', () => {
    const pane = paneWith('Tools');
    const animate = vi.fn(() => ({ cancel: vi.fn(), finished: new Promise(() => {}) }));
    Element.prototype.animate = animate as unknown as Element['animate'];

    push(pane, 'forward', () => pane.firstElementChild?.replaceWith(page('Groups')));

    const [next, old] = pane.children;
    expect(next?.textContent).toBe('Groups');
    expect(old?.textContent).toBe('Tools');
    expect(old?.getAttribute('aria-hidden')).toBe('true');
    expect((old as HTMLElement).inert).toBe(true);
    expect(animate).toHaveBeenCalledTimes(3);
    expect(animate.mock.calls[1]).toEqual([
      [{ translate: '100% 0' }, { translate: '0 0' }],
      expect.anything()
    ]);
  });

  it('removes the copy when the next push starts', () => {
    const pane = paneWith('Tools');
    Element.prototype.animate = vi.fn(() => ({
      cancel: vi.fn(),
      finished: new Promise(() => {})
    })) as unknown as Element['animate'];

    push(pane, 'forward', () => pane.firstElementChild?.replaceWith(page('Groups')));
    push(pane, 'back', () => pane.firstElementChild?.replaceWith(page('Tools')));

    expect([...pane.children].map((child) => child.textContent)).toEqual(['Tools', 'Groups']);
  });

  it('swaps without motion under reduced motion', () => {
    reduced.current = true;
    const pane = paneWith('Tools');
    push(pane, 'forward', () => pane.firstElementChild?.replaceWith(page('Groups')));
    expect([...pane.children].map((child) => child.textContent)).toEqual(['Groups']);
  });
});
