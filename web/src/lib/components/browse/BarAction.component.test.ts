import ComponentHost from '#lib/testing/ComponentHost.svelte';
import { reactiveFlag } from '#lib/testing/reactiveFlag.svelte.ts';
import { flushSync, mount, unmount, type Component, type ComponentProps } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import BarAction from './BarAction.svelte';

type ActionProps = ComponentProps<typeof BarAction>;

const Host: Component<{ component: Component<ActionProps>; props: ActionProps }> = ComponentHost;

let target: HTMLDivElement;
let component: Record<string, unknown> | null = null;

const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));

beforeEach(() => {
  target = document.createElement('div');
  document.body.appendChild(target);
});

afterEach(() => {
  if (component) void unmount(component);
  component = null;
  target.remove();
});

describe('BarAction', () => {
  it('announces a blocked action as disabled while it stays tappable', async () => {
    const blocked = reactiveFlag(true);
    const onclick = vi.fn();
    component = mount(Host, {
      target,
      props: {
        component: BarAction,
        props: {
          icon: 'M0 0',
          label: 'Trash',
          onclick,
          get blocked() {
            return blocked.value;
          }
        }
      }
    });
    flushSync();
    const button = target.querySelector('button');
    if (!button) throw new Error('no button');
    await settle();
    expect(button.getAttribute('aria-disabled')).toBe('true');
    expect(button.classList.contains('opacity-50')).toBe(true);
    button.click();
    expect(onclick).toHaveBeenCalledOnce();

    blocked.value = false;
    flushSync();
    await settle();
    expect(button.getAttribute('aria-disabled')).toBe('false');
    expect(button.classList.contains('opacity-50')).toBe(false);

    blocked.value = true;
    flushSync();
    await settle();
    expect(button.getAttribute('aria-disabled')).toBe('true');
  });
});
