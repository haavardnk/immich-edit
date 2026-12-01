import { lockedAria } from '#lib/actions/lockedAria.ts';
import { afterEach, describe, expect, it } from 'vitest';

function button(): HTMLButtonElement {
  const node = document.createElement('button');
  node.setAttribute('aria-disabled', 'false');
  document.body.append(node);
  return node;
}

const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));

afterEach(() => {
  document.body.innerHTML = '';
});

describe('lockedAria', () => {
  it('marks a locked control disabled and keeps it marked when a library resets it', async () => {
    const node = button();
    lockedAria(true)(node);
    expect(node.getAttribute('aria-disabled')).toBe('true');

    node.setAttribute('aria-disabled', 'false');
    await settle();
    expect(node.getAttribute('aria-disabled')).toBe('true');
  });

  it('leaves an unlocked control alone', () => {
    const node = button();
    expect(lockedAria(false)(node)).toBeUndefined();
    expect(node.getAttribute('aria-disabled')).toBe('false');
  });

  it('restores the native disabled state when the lock lifts', async () => {
    const node = button();
    const release = lockedAria(true)(node);
    release?.();
    node.setAttribute('aria-disabled', 'false');
    await settle();
    expect(node.getAttribute('aria-disabled')).toBe('false');

    node.disabled = true;
    lockedAria(true)(node)?.();
    expect(node.getAttribute('aria-disabled')).toBe('true');
  });
});
