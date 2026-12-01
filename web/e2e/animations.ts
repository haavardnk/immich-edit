import { expect, type Locator, type Page } from '@playwright/test';

export type Box = { x: number; y: number; width: number; height: number };

export async function settleAnimations(page: Page): Promise<void> {
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((animation) => animation.effect?.getComputedTiming().iterations !== Infinity)
        .map((animation) => animation.finished.catch(() => undefined))
    )
  );
}

export async function restingBox(target: Locator): Promise<Box> {
  let seen = '';
  await expect
    .poll(
      async () => {
        const box = JSON.stringify(await target.boundingBox());
        const settled = box !== 'null' && box === seen;
        seen = box;
        return settled;
      },
      { intervals: [100] }
    )
    .toBe(true);
  return JSON.parse(seen) as Box;
}
