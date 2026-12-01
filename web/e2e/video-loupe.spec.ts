import { expect, test, type Locator, type Page } from '@playwright/test';
import { settleAnimations } from './animations';
import { cullBar, loupeToolbar, tile } from './browse';
import { asVideo, installMocks, numberedAssets, type MockAssetSummary } from './helpers';
import { longPress, openTileLoupe, swipe, tapAt, type TouchPoint } from './touch';
import { mockVideoStream, type VideoStream } from './videoMocks';

const [FIRST, CLIP, LAST] = numberedAssets(3) as [
  MockAssetSummary,
  MockAssetSummary,
  MockAssetSummary
];
const VIDEO = asVideo(CLIP, 3_000);
const ASSETS = [FIRST, VIDEO, LAST];
const PHONE_LANDSCAPE = { width: 915, height: 412 };

function media(page: Page): Locator {
  return page.getByTestId('video-media');
}

function controls(page: Page): Locator {
  return page.getByRole('toolbar', { name: 'Video controls' });
}

function stepNext(page: Page): Locator {
  return page.locator('[aria-label="Next"]');
}

function heading(page: Page): Locator {
  return loupeToolbar(page).getByRole('heading');
}

function playback(page: Page) {
  return media(page).evaluate((video: HTMLVideoElement) => ({
    paused: video.paused,
    muted: video.muted,
    time: video.currentTime
  }));
}

async function expectControls(page: Page, shown: boolean): Promise<void> {
  if (shown) {
    await expect(controls(page)).not.toHaveAttribute('inert');
    await expect(controls(page)).toHaveCSS('opacity', '1');
  } else {
    await expect(controls(page)).toHaveAttribute('inert', { timeout: 5_000 });
    await expect(controls(page)).toHaveCSS('opacity', '0');
  }
}

async function expectPlaying(page: Page, playing = true): Promise<void> {
  await expect.poll(async () => (await playback(page)).paused).toBe(!playing);
}

function fullscreenTag(page: Page): Promise<string | null> {
  return page.evaluate(() => document.fullscreenElement?.tagName ?? null);
}

async function boxOf(target: Locator) {
  const box = await target.boundingBox();
  if (!box) throw new Error('nothing to measure');
  return box;
}

async function centreOf(target: Locator): Promise<TouchPoint> {
  const box = await boxOf(target);
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function expectAbove(upper: Locator, lower: Locator): Promise<void> {
  const [top, bottom] = await Promise.all([boxOf(upper), boxOf(lower)]);
  expect(top.y + top.height).toBeLessThanOrEqual(bottom.y + 1);
}

async function openVideo(page: Page, prepare?: (stream: VideoStream) => void) {
  await installMocks(page, { assets: ASSETS, metadataPushConsented: true });
  const stream = await mockVideoStream(page);
  prepare?.(stream);
  await page.goto('/photos');
  await openTileLoupe(page, tile(page, VIDEO.originalFileName));
  await expect(heading(page)).toHaveText(VIDEO.originalFileName);
  return stream;
}

test('a video plays in the loupe and answers the play, mute and seek keys', async ({ page }) => {
  await openVideo(page);
  await expectPlaying(page);
  await expectControls(page, true);
  await expect(page.getByTestId('video-poster')).toHaveClass(/opacity-0/);

  await page.keyboard.press('Space');
  await expectPlaying(page, false);
  await page.keyboard.press('k');
  await expectPlaying(page);
  await page.keyboard.press('k');
  await page.keyboard.press('m');
  await expect.poll(async () => (await playback(page)).muted).toBe(true);
  await page.keyboard.press('m');
  await expect.poll(async () => (await playback(page)).muted).toBe(false);

  await media(page).evaluate((video: HTMLVideoElement) => (video.currentTime = 2));
  await page.keyboard.press('Shift+ArrowLeft');
  await expect.poll(async () => (await playback(page)).time).toBe(0);
  await page.keyboard.press('Shift+ArrowRight');
  await expect.poll(async () => (await playback(page)).time).toBeGreaterThan(2.5);
  await expect(heading(page)).toHaveText(VIDEO.originalFileName);

  await page.keyboard.press('ArrowRight');
  await expect(heading(page)).toHaveText(LAST.originalFileName);
  await expect(media(page)).toHaveCount(0);
});

test('a click toggles playback and idle controls fade while playing', async ({ page }) => {
  await page.clock.install();
  await openVideo(page);
  await expectPlaying(page);
  const centre = await centreOf(media(page));

  await page.mouse.click(centre.x, centre.y);
  await expectPlaying(page, false);
  await page.clock.runFor(5_000);
  await expectControls(page, true);

  await page.mouse.click(centre.x, centre.y);
  await expectPlaying(page);
  await page.clock.runFor(5_000);
  await expectControls(page, false);
  await expect(stepNext(page)).toHaveAttribute('inert');
  await page.mouse.move(centre.x + 20, centre.y + 20);
  await expectControls(page, true);
  await expect(stepNext(page)).not.toHaveAttribute('inert');
});

test('Space after a click on a player button toggles playback once', async ({ page }) => {
  await openVideo(page);
  await expectPlaying(page);

  await controls(page).getByRole('button', { name: 'pause', exact: true }).click();
  await expectPlaying(page, false);
  await page.keyboard.press('Space');
  await expectPlaying(page);

  await controls(page).getByRole('button', { name: 'mute', exact: true }).click();
  await expect.poll(async () => (await playback(page)).muted).toBe(true);
  await page.keyboard.press('Space');
  await expectPlaying(page, false);
  expect((await playback(page)).muted).toBe(true);
});

test('the controls stay up while the keyboard is in them', async ({ page }) => {
  await page.clock.install();
  await openVideo(page);
  await expectPlaying(page);
  await page.keyboard.press('Space');
  await expectPlaying(page, false);

  const play = controls(page).getByRole('button', { name: 'play', exact: true });
  await play.focus();
  await page.keyboard.press('Enter');
  await expectPlaying(page);
  await page.clock.runFor(5_000);
  await expectControls(page, true);
  await expect(controls(page).getByRole('button', { name: 'pause', exact: true })).toBeFocused();

  await controls(page).getByRole('button', { name: 'pause', exact: true }).blur();
  await page.clock.runFor(5_000);
  await expectControls(page, false);
});

test('a photo beside a video preloads its poster, not the stream', async ({ page }) => {
  await installMocks(page, { assets: ASSETS, metadataPushConsented: true });
  const stream = await mockVideoStream(page);
  await page.goto('/photos');
  await openTileLoupe(page, tile(page, FIRST.originalFileName));
  await expect(heading(page)).toHaveText(FIRST.originalFileName);
  await expect(page.getByRole('button', { name: /^Zoom (Fit|\d+%)$/ })).toBeVisible();
  expect(stream.requests).toEqual([]);

  await page.keyboard.press('ArrowRight');
  await expectPlaying(page);
  expect(stream.requests.length).toBeGreaterThan(0);
});

test('a video loupe hides the zoom tools and locks the editor', async ({ page }) => {
  await openVideo(page);
  await expect(page.getByRole('button', { name: /^Zoom (Fit|\d+%)$/ })).toBeHidden();
  const edit = loupeToolbar(page).getByRole('button', { name: 'Edit', exact: true });
  await expect(edit).toBeDisabled();

  await page.keyboard.press('d');
  await expect(
    page.getByRole('status').filter({ hasText: 'Videos cannot be edited.' })
  ).toBeVisible();
  await expect(page).toHaveURL(/\/photos/);

  await page.keyboard.press('ArrowLeft');
  await expect(heading(page)).toHaveText(FIRST.originalFileName);
  await expect(page.getByRole('button', { name: /^Zoom (Fit|\d+%)$/ })).toBeVisible();

  await page.keyboard.press('ArrowRight');
  await expect(heading(page)).toHaveText(VIDEO.originalFileName);
  await page.keyboard.press('ArrowLeft');
  await expect(heading(page)).toHaveText(FIRST.originalFileName);
  await settleAnimations(page);
  await expect(page.getByRole('button', { name: /^Zoom (Fit|\d+%)$/ })).toBeVisible();
});

test('F puts the player itself into fullscreen and back', async ({ page }) => {
  await openVideo(page);
  await expectPlaying(page);

  await page.keyboard.press('f');
  await expect.poll(() => fullscreenTag(page)).toBe('MEDIA-CONTROLLER');
  await page.keyboard.press('f');
  await expect.poll(() => fullscreenTag(page)).toBeNull();
  await expect(heading(page)).toHaveText(VIDEO.originalFileName);
});

test('a video the browser cannot decode shows a notice and retries', async ({ page }) => {
  const stream = await openVideo(page, (s) => (s.broken = true));
  const notice = page.getByRole('alert').filter({ hasText: "This video can't play" });
  await expect(notice).toBeVisible();
  await expect(page.getByTestId('video-poster')).not.toHaveClass(/opacity-0/);

  stream.broken = false;
  await notice.getByRole('button', { name: 'Retry' }).click();
  await expect(notice).toBeHidden();
  await expectPlaying(page);
});

test('compare shows a video as a poster that opens it in single view', async ({ page }) => {
  await openVideo(page);
  await page.keyboard.press('c');
  const poster = page.getByTestId('loupe-poster-pane');
  await expect(poster).toBeVisible();
  await expect(media(page)).toHaveCount(0);
  await expect(poster.getByRole('img', { name: 'Video, 0:03' })).toBeVisible();

  await poster.getByRole('button', { name: 'Play in Single view' }).click();
  await expect(poster).toHaveCount(0);
  await expect(heading(page)).toHaveText(VIDEO.originalFileName);
  await expectPlaying(page);
});

test.describe('videos on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('controls sit above the cull bar and a swipe beside them steps on', async ({ page }) => {
    await openVideo(page);
    await expectPlaying(page);
    await expectControls(page, true);
    await expectAbove(controls(page), cullBar(page));
    await expect(cullBar(page).getByRole('button', { name: 'Edit', exact: true })).toHaveAttribute(
      'aria-disabled',
      'true'
    );

    const top = await media(page).boundingBox();
    if (!top) throw new Error('no video');
    const from = { x: top.x + top.width * 0.8, y: top.y + top.height * 0.3 };
    await swipe(page, from, { x: top.x + top.width * 0.2, y: from.y });
    await expect(heading(page)).toHaveText(LAST.originalFileName);
    await expect(media(page)).toHaveCount(0);
  });

  test('a tap shows and hides the controls while playing', async ({ page }) => {
    await openVideo(page);
    await expectPlaying(page);
    const centre = await centreOf(media(page));
    await expectControls(page, false);
    await tapAt(page, centre.x, centre.y);
    await expectControls(page, true);
    await expectPlaying(page);
    await tapAt(page, centre.x, centre.y);
    await expectControls(page, false);
  });

  test('landscape plays immersive with the bars over the video', async ({ page }) => {
    await page.setViewportSize(PHONE_LANDSCAPE);
    await openVideo(page);
    await expectPlaying(page);
    const top = page.locator('[data-immersive-chrome="top"]');
    const bottom = page.locator('[data-immersive-chrome="bottom"]');
    await expect(top.getByRole('navigation', { name: 'Loupe toolbar' })).toBeVisible();
    await expect(bottom.getByRole('navigation', { name: 'Photo actions' })).toHaveAttribute(
      'data-density',
      'row'
    );
    expect((await boxOf(media(page))).height).toBeCloseTo(PHONE_LANDSCAPE.height, 0);
    await expectAbove(controls(page).locator('[data-video-scrub]'), bottom);

    await expect(bottom).toHaveAttribute('inert', { timeout: 5_000 });
    await expect(top).toHaveAttribute('inert');
    await expectControls(page, false);
    await expect(stepNext(page)).toHaveCSS('opacity', '0');
    const centre = await centreOf(media(page));
    await tapAt(page, centre.x, centre.y);
    await expect(bottom).not.toHaveAttribute('inert');
    await expectControls(page, true);
    await bottom.getByRole('button', { name: 'Favorite', exact: true }).tap();
    await expect(bottom.getByRole('button', { name: 'Unfavorite', exact: true })).toBeVisible();
  });
});

test.describe('videos on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('a video plays under the wide bar and its strip item refuses the editor', async ({
    page
  }) => {
    await openVideo(page);
    await expectPlaying(page);
    await expect(cullBar(page)).toHaveAttribute('data-density', 'row');
    await expect(page.getByRole('button', { name: /^Zoom (Fit|\d+%)$/ })).toBeHidden();
    await expect(
      loupeToolbar(page).getByRole('button', { name: 'Edit', exact: true })
    ).toHaveAttribute('aria-disabled', 'true');

    const strip = page.getByTestId('filmstrip-scroll');
    const thumb = strip.getByRole('button', { name: VIDEO.originalFileName, exact: true });
    await expect(thumb.getByRole('img', { name: 'Video' })).toBeVisible();
    const point = await centreOf(thumb);
    await longPress(page, point.x, point.y);
    const menu = page.getByRole('dialog', { name: 'Actions' });
    const open = menu.getByRole('button', { name: 'Open in editor' });
    await expect(open).toHaveAttribute('aria-disabled', 'true');
    await open.tap({ force: true });
    await expect(
      page.getByRole('status').filter({ hasText: 'Videos cannot be edited.' })
    ).toBeVisible();
    await expect(page).toHaveURL(/\/photos/);
  });
});

test('@touch-smoke a video plays in the loupe on an iPhone', async ({ page }) => {
  await installMocks(page, { assets: ASSETS, metadataPushConsented: true });
  await mockVideoStream(page);
  await page.goto('/photos');
  await tile(page, VIDEO.originalFileName).tap();
  await expect(heading(page)).toHaveText(VIDEO.originalFileName);
  await expect(page.getByTestId('video-poster')).toHaveClass(/opacity-0/);
  await expectControls(page, true);
});
