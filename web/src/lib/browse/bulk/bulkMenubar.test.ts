// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const layoutMock = await vi.hoisted(async () => import('#lib/testing/layoutMock.ts'));

vi.mock('#lib/device/layout.svelte.ts', () => ({ layout: layoutMock.fakeLayout }));

const { bulkMenubar } = await import('./bulkMenubar.svelte.ts');

function trigger(menu: string, disabled = false): HTMLButtonElement {
  const button = document.createElement('button');
  button.dataset['bulkMenu'] = menu;
  button.disabled = disabled;
  document.body.append(button);
  return button;
}

beforeEach(() => {
  layoutMock.resetLayout();
  bulkMenubar.close();
});
afterEach(() => document.body.replaceChildren());

describe('bulkMenubar', () => {
  it('keeps one menu open and resets its flyout when another opens', () => {
    bulkMenubar.setMenu('Organise', true);
    bulkMenubar.setFlyout('albums', true);
    bulkMenubar.setMenu('Edits', true);
    expect(bulkMenubar.menu).toBe('Edits');
    expect(bulkMenubar.flyout).toBeNull();
  });

  it('ignores a close from a menu that is no longer open', () => {
    bulkMenubar.setMenu('Organise', true);
    bulkMenubar.setMenu('Edits', true);
    bulkMenubar.setMenu('Organise', false);
    expect(bulkMenubar.menu).toBe('Edits');
  });

  it('switches on hover only while a menu is open', () => {
    bulkMenubar.hover('Edits');
    expect(bulkMenubar.menu).toBeNull();
    bulkMenubar.setMenu('Organise', true);
    bulkMenubar.hover('Edits');
    expect(bulkMenubar.menu).toBe('Edits');
  });

  it('steps through enabled menus in bar order and wraps', () => {
    trigger('Organise');
    trigger('Edits');
    trigger('Metadata', true);
    bulkMenubar.setMenu('Edits', true);
    bulkMenubar.step('Edits', 1);
    expect(bulkMenubar.menu).toBe('Organise');
    bulkMenubar.step('Organise', -1);
    expect(bulkMenubar.menu).toBe('Edits');
  });

  it('closes a flyout only when it is the open one', () => {
    bulkMenubar.setMenu('Organise', true);
    bulkMenubar.setFlyout('tags', true);
    bulkMenubar.setFlyout('albums', false);
    expect(bulkMenubar.flyout).toBe('tags');
    bulkMenubar.setFlyout('tags', false);
    expect(bulkMenubar.flyout).toBeNull();
  });

  it('opens a touch flyout as its own sheet once the menu closes', () => {
    layoutMock.resetLayout({ mode: 'touch' });
    bulkMenubar.setMenu('Organise', true);
    bulkMenubar.setFlyout('albums', true);
    expect(bulkMenubar.flyout).toBeNull();
    expect(bulkMenubar.sheet).toBeNull();
    bulkMenubar.setMenu('Organise', false);
    expect(bulkMenubar.sheet).toBe('albums');
    bulkMenubar.setSheet('tags', false);
    expect(bulkMenubar.sheet).toBe('albums');
    bulkMenubar.close();
    expect(bulkMenubar.sheet).toBeNull();
  });

  it('drops a queued touch flyout when another menu opens', () => {
    layoutMock.resetLayout({ mode: 'touch' });
    bulkMenubar.setMenu('Organise', true);
    bulkMenubar.setFlyout('albums', true);
    bulkMenubar.setMenu('Edits', true);
    bulkMenubar.close();
    expect(bulkMenubar.sheet).toBeNull();
  });
});
