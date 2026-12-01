import { expect, type Page } from '@playwright/test';
import type { Box } from './animations';

export type Ghosts = { count: () => Promise<number>; starts: () => Promise<Box[]> };

export async function watchGhosts(page: Page): Promise<Ghosts> {
  await page.evaluate(() => {
    const starts: { x: number; y: number; width: number; height: number }[] = [];
    Reflect.set(window, '__ghosts', starts);
    new MutationObserver((records) => {
      for (const record of records)
        for (const node of record.addedNodes)
          if (node instanceof HTMLCanvasElement)
            starts.push({
              x: parseFloat(node.style.left),
              y: parseFloat(node.style.top),
              width: parseFloat(node.style.width),
              height: parseFloat(node.style.height)
            });
    }).observe(document.body, { childList: true });
  });
  const starts = (): Promise<Box[]> =>
    page.evaluate(() => [...(Reflect.get(window, '__ghosts') as Box[])]);
  return { count: async () => (await starts()).length, starts };
}

export function expectStartsAt(starts: readonly Box[], expected: readonly Box[]): void {
  expect(starts).toHaveLength(expected.length);
  for (const want of expected) {
    const match = starts.some(
      (start) =>
        Math.abs(start.x - want.x) < 2 &&
        Math.abs(start.y - want.y) < 2 &&
        Math.abs(start.width - want.width) < 2 &&
        Math.abs(start.height - want.height) < 2
    );
    expect(match, JSON.stringify({ want, starts })).toBe(true);
  }
}
