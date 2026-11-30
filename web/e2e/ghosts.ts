import { expect, type Locator, type Page } from '@playwright/test';

export type Rect = { x: number; y: number; width: number; height: number };

export type Ghosts = { count: () => Promise<number>; starts: () => Promise<Rect[]> };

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
  const starts = (): Promise<Rect[]> =>
    page.evaluate(() => [...(Reflect.get(window, '__ghosts') as Rect[])]);
  return { count: async () => (await starts()).length, starts };
}

export async function rectOf(locator: Locator): Promise<Rect> {
  let last = '';
  await expect
    .poll(async () => {
      const seen = JSON.stringify(await locator.boundingBox());
      const still = seen === last;
      last = seen;
      return still;
    })
    .toBe(true);
  const box = await locator.boundingBox();
  if (!box) throw new Error('no box');
  return box;
}

export function expectStartsAt(starts: readonly Rect[], expected: readonly Rect[]): void {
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
