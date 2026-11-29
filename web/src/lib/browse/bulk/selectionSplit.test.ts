import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const layoutMock = await vi.hoisted(async () => import('#lib/testing/layoutMock.ts'));

vi.mock('#lib/device/layout.svelte.ts', () => ({ layout: layoutMock.fakeLayout }));

const { SelectionSplit } = await import('./selectionSplit.svelte.ts');

class ObserverFake {
  static all: ObserverFake[] = [];

  disconnected = false;

  constructor(readonly callback: () => void) {
    ObserverFake.all.push(this);
  }

  observe(): void {}

  disconnect(): void {
    this.disconnected = true;
  }
}

class BarFake {
  attributes = new Set<string>();
  probed: boolean[] = [];

  constructor(
    public clientWidth: number,
    public oneRowWidth: number
  ) {}

  get scrollWidth(): number {
    const split = this.attributes.has('data-split');
    this.probed.push(split);
    return split ? this.clientWidth : this.oneRowWidth;
  }

  hasAttribute(name: string): boolean {
    return this.attributes.has(name);
  }

  setAttribute(name: string): void {
    this.attributes.add(name);
  }

  removeAttribute(name: string): void {
    this.attributes.delete(name);
  }
}

function attach(bar: BarFake): { split: InstanceType<typeof SelectionSplit>; detach: () => void } {
  const split = new SelectionSplit();
  const detach = split.measure(bar as unknown as HTMLElement);
  if (typeof detach !== 'function') throw new Error('measure must return a cleanup');
  return { split, detach };
}

function notify(): void {
  for (const observer of ObserverFake.all) observer.callback();
}

beforeEach(() => {
  ObserverFake.all = [];
  vi.stubGlobal('ResizeObserver', ObserverFake);
  vi.stubGlobal('MutationObserver', ObserverFake);
});

afterEach(() => {
  vi.unstubAllGlobals();
  layoutMock.resetLayout();
});

describe('SelectionSplit', () => {
  it('always splits on a phone in portrait', () => {
    layoutMock.resetLayout({ mode: 'touch', phone: true });
    const { split } = attach(new BarFake(1000, 400));
    notify();
    expect(split.split).toBe(true);
  });

  it('splits when one row overflows and rejoins when the bar widens', () => {
    layoutMock.resetLayout({ mode: 'touch' });
    const bar = new BarFake(900, 1000);
    const { split } = attach(bar);
    notify();
    expect(split.split).toBe(true);

    bar.clientWidth = 1100;
    notify();
    expect(split.split).toBe(false);
  });

  it('measures the one-row width while split and restores the split attribute', () => {
    layoutMock.resetLayout({ mode: 'touch' });
    const bar = new BarFake(900, 1000);
    const { split } = attach(bar);
    notify();
    bar.setAttribute('data-split');

    bar.oneRowWidth = 800;
    notify();

    expect(split.split).toBe(false);
    expect(bar.probed.at(-1)).toBe(false);
    expect(bar.hasAttribute('data-split')).toBe(true);
  });

  it('disconnects both observers on cleanup', () => {
    const { detach } = attach(new BarFake(900, 800));
    detach();
    expect(ObserverFake.all.map((observer) => observer.disconnected)).toEqual([true, true]);
  });
});
