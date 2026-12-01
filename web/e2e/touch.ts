import { expect, type CDPSession, type Locator, type Page } from '@playwright/test';
import { restingBox } from './animations';

export type TouchPoint = { x: number; y: number };

type TouchType = 'touchStart' | 'touchMove' | 'touchEnd' | 'touchCancel';

const sessions = new WeakMap<Page, Promise<CDPSession>>();

function session(page: Page): Promise<CDPSession> {
  const browser = page.context().browser()?.browserType().name();
  if (browser !== undefined && browser !== 'chromium') {
    throw new Error(`CDP touch input needs Chromium, not ${browser}`);
  }
  const existing = sessions.get(page);
  if (existing) return existing;
  const created = page.context().newCDPSession(page);
  sessions.set(page, created);
  return created;
}

async function dispatch(page: Page, type: TouchType, points: readonly TouchPoint[]): Promise<void> {
  const client = await session(page);
  await client.send('Input.dispatchTouchEvent', {
    type,
    touchPoints: points.map((point, id) => ({ x: point.x, y: point.y, id }))
  });
}

function between(from: TouchPoint, to: TouchPoint, t: number): TouchPoint {
  return { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t };
}

export async function tapAt(page: Page, x: number, y: number): Promise<void> {
  await dispatch(page, 'touchStart', [{ x, y }]);
  await dispatch(page, 'touchEnd', []);
}

export async function tapCentre(page: Page, target: Locator): Promise<void> {
  const box = await restingBox(target);
  await tapAt(page, box.x + box.width / 2, box.y + box.height / 2);
}

export async function doubleTapAt(page: Page, x: number, y: number): Promise<void> {
  await tapAt(page, x, y);
  await tapAt(page, x, y);
}

export async function doubleTapCentre(page: Page, target: Locator): Promise<void> {
  const box = await restingBox(target);
  await doubleTapAt(page, box.x + box.width / 2, box.y + box.height / 2);
}

export async function openTileLoupe(page: Page, tile: Locator): Promise<void> {
  await tile.waitFor();
  if ((await page.locator('html').getAttribute('data-layout')) === 'touch') {
    const coarse = await page.evaluate(() => matchMedia('(pointer: coarse)').matches);
    await (coarse ? tapCentre(page, tile) : tile.click());
    return;
  }
  await tile.locator('> a').click({ position: { x: 8, y: 8 } });
}

export async function longPress(page: Page, x: number, y: number, ms = 700): Promise<void> {
  await dispatch(page, 'touchStart', [{ x, y }]);
  await page.waitForTimeout(ms);
  await dispatch(page, 'touchEnd', []);
}

export async function longPressUntil(page: Page, target: Locator, shown: Locator): Promise<void> {
  await target.scrollIntoViewIfNeeded();
  const box = await target.boundingBox();
  if (!box) throw new Error('nothing to press');
  await dispatch(page, 'touchStart', [{ x: box.x + box.width / 2, y: box.y + box.height / 2 }]);
  try {
    await expect(shown).toBeVisible();
  } finally {
    await dispatch(page, 'touchEnd', []);
  }
}

type Glide = { steps?: number; stepMs?: number };

const REST_MS = 150;

export async function touchGlide(
  page: Page,
  from: TouchPoint,
  to: TouchPoint,
  { steps = 12, stepMs = 16 }: Glide = {}
): Promise<void> {
  await dispatch(page, 'touchStart', [from]);
  for (let step = 1; step <= steps; step += 1) {
    await page.waitForTimeout(stepMs);
    await dispatch(page, 'touchMove', [between(from, to, step / steps)]);
  }
}

export async function liftAtRest(page: Page): Promise<void> {
  await page.waitForTimeout(REST_MS);
  await dispatch(page, 'touchEnd', []);
}

export async function drag(
  page: Page,
  from: TouchPoint,
  to: TouchPoint,
  pace: Glide = {}
): Promise<void> {
  await touchGlide(page, from, to, pace);
  await liftAtRest(page);
}

export async function swipe(
  page: Page,
  from: TouchPoint,
  to: TouchPoint,
  pace: Glide = {}
): Promise<void> {
  await touchGlide(page, from, to, pace);
  await dispatch(page, 'touchEnd', []);
}

export async function pinch(
  page: Page,
  center: TouchPoint,
  fromDistance: number,
  toDistance: number,
  { steps = 12, stepMs = 16 }: { steps?: number; stepMs?: number } = {}
): Promise<void> {
  const fingers = (distance: number): TouchPoint[] => [
    { x: center.x - distance / 2, y: center.y },
    { x: center.x + distance / 2, y: center.y }
  ];
  await dispatch(page, 'touchStart', fingers(fromDistance));
  for (let step = 1; step <= steps; step += 1) {
    await page.waitForTimeout(stepMs);
    const distance = fromDistance + (toDistance - fromDistance) * (step / steps);
    await dispatch(page, 'touchMove', fingers(distance));
  }
  await dispatch(page, 'touchEnd', []);
}

export async function touchDown(page: Page, point: TouchPoint): Promise<void> {
  await dispatch(page, 'touchStart', [point]);
}

export async function twoFingerTap(page: Page, center: TouchPoint, spread = 80): Promise<void> {
  await dispatch(page, 'touchStart', [
    { x: center.x - spread / 2, y: center.y },
    { x: center.x + spread / 2, y: center.y }
  ]);
  await dispatch(page, 'touchEnd', []);
}

export async function touchMoveTo(page: Page, point: TouchPoint): Promise<void> {
  await dispatch(page, 'touchMove', [point]);
}

export async function touchUp(page: Page): Promise<void> {
  await dispatch(page, 'touchEnd', []);
}

export async function fingersDown(page: Page, points: readonly TouchPoint[]): Promise<void> {
  await dispatch(page, 'touchStart', points);
}

export async function fingersMove(page: Page, points: readonly TouchPoint[]): Promise<void> {
  await dispatch(page, 'touchMove', points);
}
