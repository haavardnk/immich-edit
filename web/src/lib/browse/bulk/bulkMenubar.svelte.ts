import { layout } from '#lib/device/layout.svelte.ts';

const TRIGGER = '[data-bulk-menu]';
const UNAVAILABLE = ':disabled, [aria-disabled="true"]';

class BulkMenubar {
  menu = $state<string | null>(null);
  flyout = $state<string | null>(null);
  sheet = $state<string | null>(null);
  #queued: string | null = null;

  setMenu(menu: string, open: boolean): void {
    if (open && this.menu !== menu) {
      this.menu = menu;
      this.flyout = null;
      this.#queued = null;
    } else if (!open && this.menu === menu) {
      this.close();
    }
  }

  setFlyout(flyout: string, open: boolean): void {
    if (open && layout.mode === 'touch') this.#queued = flyout;
    else if (open) this.flyout = flyout;
    else if (this.flyout === flyout) this.flyout = null;
  }

  setSheet(sheet: string, open: boolean): void {
    if (open) this.sheet = sheet;
    else if (this.sheet === sheet) this.sheet = null;
  }

  close(): void {
    this.sheet = this.#queued;
    this.#queued = null;
    this.menu = null;
    this.flyout = null;
  }

  hover(menu: string): void {
    if (this.menu !== null) this.setMenu(menu, true);
  }

  step(from: string, delta: 1 | -1): void {
    const menus = [...document.querySelectorAll<HTMLElement>(TRIGGER)]
      .filter((trigger) => !trigger.matches(UNAVAILABLE))
      .map((trigger) => trigger.dataset['bulkMenu'] ?? '');
    const at = menus.indexOf(from);
    if (at < 0 || menus.length < 2) return;
    this.setMenu(menus[(at + delta + menus.length) % menus.length]!, true);
  }
}

export const bulkMenubar = new BulkMenubar();
