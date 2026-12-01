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

export async function resizeSettled(
  page: Page,
  size: { width: number; height: number }
): Promise<void> {
  await page.setViewportSize(size);
  await page.waitForFunction(
    ({ width, height }) => window.innerWidth === width && window.innerHeight === height,
    size
  );
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  );
  await settleAnimations(page);
}

type Settle<T> = { intervals?: number[]; timeout?: number; accept?: (value: T) => boolean };

export async function settledValue<T>(
  read: () => Promise<T> | T,
  { intervals = [100], timeout, accept = () => true }: Settle<T> = {}
): Promise<T> {
  let seen = '';
  let value: T | undefined;
  await expect
    .poll(
      async () => {
        const now = await read();
        const key = JSON.stringify(now);
        const settled = accept(now) && key === seen;
        seen = key;
        value = now;
        return settled;
      },
      timeout === undefined ? { intervals } : { intervals, timeout }
    )
    .toBe(true);
  return value as T;
}

export async function restingBox(target: Locator): Promise<Box> {
  const box = await settledValue(() => target.boundingBox(), { accept: (now) => now !== null });
  return box!;
}

export async function stillBox(page: Page, selector: string, ms: number): Promise<number> {
  return page.evaluate(
    ([target, span]) =>
      new Promise<number>((done) => {
        const started = performance.now();
        let first: DOMRect | null = null;
        let drift = 0;
        const sample = (): void => {
          const box = document.querySelector(target)?.getBoundingClientRect() ?? null;
          if (box && first) {
            drift = Math.max(
              drift,
              Math.abs(box.x - first.x),
              Math.abs(box.y - first.y),
              Math.abs(box.width - first.width),
              Math.abs(box.height - first.height)
            );
          }
          first ??= box;
          if (performance.now() - started < span) requestAnimationFrame(sample);
          else done(first ? drift : Number.POSITIVE_INFINITY);
        };
        requestAnimationFrame(sample);
      }),
    [selector, ms] as const
  );
}
