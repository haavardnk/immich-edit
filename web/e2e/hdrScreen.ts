import type { Page } from '@playwright/test';

export async function emulateHdrScreen(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const native = window.matchMedia.bind(window);
    window.matchMedia = (query: string): MediaQueryList => {
      if (!query.includes('dynamic-range: high')) return native(query);
      const quiet = (): void => {};
      return {
        matches: true,
        media: query,
        onchange: null,
        addEventListener: quiet,
        removeEventListener: quiet,
        addListener: quiet,
        removeListener: quiet,
        dispatchEvent: () => false
      };
    };
  });
}
