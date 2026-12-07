import ComponentHost from '#lib/testing/ComponentHost.svelte';
import type { PartsGroup } from '#lib/types/masks.ts';
import { flushSync, mount, unmount, type Component, type ComponentProps } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import MaskPersonParts from './MaskPersonParts.svelte';

type PartsProps = ComponentProps<typeof MaskPersonParts>;

const Host: Component<{ component: Component<PartsProps>; props: PartsProps }> = ComponentHost;

const PARTS: PartsGroup[] = [
  {
    id: 'face',
    name: 'Face',
    parts: [
      { id: 'eyes', name: 'Eyes', group: 'face' },
      { id: 'lips', name: 'Lips', group: 'face' }
    ]
  },
  {
    id: 'body',
    name: 'Body',
    parts: [
      { id: 'skin', name: 'Skin', group: 'body' },
      { id: 'hair', name: 'Hair', group: 'body' },
      { id: 'hands', name: 'Hands', group: 'body' }
    ]
  }
];

let target: HTMLDivElement;
let component: Record<string, unknown> | null = null;

function render(onpick = vi.fn(), peopleMasks = true): void {
  component = mount(Host, {
    target,
    props: {
      component: MaskPersonParts,
      props: { assetId: 'asset', face: null, peopleMasks, parts: PARTS, busy: false, onpick }
    }
  });
  flushSync();
}

function button(text: string): HTMLButtonElement {
  const found = Array.from(target.querySelectorAll('button')).find(
    (node) => node.textContent?.trim().startsWith(text) ?? false
  );
  if (!found) throw new Error(`no button ${text}`);
  return found;
}

beforeEach(() => {
  target = document.createElement('div');
  document.body.appendChild(target);
});

afterEach(() => {
  if (component) void unmount(component);
  component = null;
  target.remove();
});

describe('MaskPersonParts', () => {
  it('names each group by its caption and lists its parts', () => {
    render();

    const groups = Array.from(target.querySelectorAll('[role="group"]')).map((group) => {
      const caption = document.getElementById(group.getAttribute('aria-labelledby') ?? '');
      const parts = Array.from(group.querySelectorAll('button')).map((b) => b.textContent?.trim());
      return [caption?.textContent?.trim(), parts];
    });
    expect(groups).toEqual([
      ['Face', ['Eyes', 'Lips']],
      ['Body', ['Skin', 'Hair', 'Hands']]
    ]);
  });

  it('picks the whole of everyone or one part of everyone', () => {
    const onpick = vi.fn();
    render(onpick);

    button('Whole person').click();
    button('Hands').click();

    expect(onpick.mock.calls).toEqual([[{ kind: 'people' }], [{ kind: 'parts', part: 'hands' }]]);
  });

  it('locks Whole person without EoMT and keeps the parts', () => {
    const onpick = vi.fn();
    render(onpick, false);

    const whole = button('Whole person');
    expect(whole.getAttribute('aria-label')).toBe('Whole person Needs EoMT Small');
    expect(whole.getAttribute('aria-disabled')).toBe('true');
    whole.click();
    button('Lips').click();

    expect(onpick.mock.calls.map(([pick]) => pick.kind)).toEqual(['locked', 'parts']);
  });
});
