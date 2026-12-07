import { expect, test } from '@playwright/test';
import { restingBox } from './animations';
import { json, makePng, numberedAssets } from './helpers';
import { tapCentre } from './touch';
import { addFromSheet, cards, modes, openMasks, savedLayers, shapes, sheet } from './touchMasks';

test.describe('touch mask layers on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('an empty tray starts a mask from one tap on a quick tool', async ({ page }) => {
    await openMasks(page);
    const quick = page.getByRole('region', { name: 'New mask' });
    await expect(quick.getByRole('button')).toHaveText([
      'Subject',
      'Sky',
      'Background',
      'Brush',
      'Linear',
      'Radial',
      'All tools'
    ]);
    await quick.getByRole('button', { name: 'Brush', exact: true }).tap();
    await expect(quick).toHaveCount(0);
    await expect(page.getByRole('slider', { name: 'Brush size' })).toBeVisible();
  });

  test('the add sheet lists AI tools then shapes in the desktop order', async ({ page }) => {
    await openMasks(page);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await expect(dialog.getByText('Pick a tool to start a mask.')).toBeVisible();
    const tools = dialog.locator('[data-menu-row]');
    const names = await tools.evaluateAll((rows) =>
      rows.map((row) => row.getAttribute('aria-label'))
    );
    expect(names).toEqual([
      'Subject',
      'Background',
      'Sky',
      'Depth Needs a model download',
      'Click to select',
      'Box select',
      'Linear gradient',
      'Radial gradient',
      'Brush',
      'Polygon',
      'Luminance range',
      'Color range'
    ]);
    await expect(dialog.getByRole('button', { name: /^Depth/ })).toContainText(
      'Needs a model download'
    );
    await dialog.getByRole('button', { name: 'Cancel' }).tap();
    await expect(dialog).toHaveCount(0);
  });

  test('an AI shape does not paint, fixes objects on demand and adds a brush through Subtract', async ({
    page
  }) => {
    await page.route('**/masks/generate', (route) =>
      route.fulfill(
        json({
          raster_id: 'r1',
          prob_raster_id: 'p1',
          width: 60,
          height: 40,
          model_id: 'ormbg',
          backend: 'cpu',
          elapsed_ms: 5
        })
      )
    );
    await openMasks(page);
    await addFromSheet(page, page.getByRole('button', { name: 'All tools' }), 'Subject');
    const tool = page.getByRole('region', { name: 'Adjustments' });
    await expect(shapes(page)).toHaveCount(1);
    await expect(page.getByRole('slider', { name: 'Brush size' })).toHaveCount(0);
    for (const name of ['Add object', 'Remove object']) {
      await expect(tool.getByRole('button', { name, exact: true })).toHaveAttribute(
        'aria-pressed',
        'false'
      );
    }
    const add = tool.getByRole('button', { name: 'Add object', exact: true });
    await add.tap();
    await expect(add).toHaveAttribute('aria-pressed', 'true');
    await add.tap();
    await expect(add).toHaveAttribute('aria-pressed', 'false');

    await page.getByRole('button', { name: 'Subtract', exact: true }).tap();
    const picker = sheet(page);
    await expect(picker.getByText(/^Subtract from/).first()).toBeVisible();
    const names = await picker
      .locator('[data-menu-row]')
      .evaluateAll((rows) => rows.map((row) => row.getAttribute('aria-label')));
    expect(names.slice(0, 2)).toEqual(['Brush', 'Linear gradient']);
    await picker.getByRole('button', { name: 'Brush', exact: true }).tap();
    await expect(page.getByRole('slider', { name: 'Brush size' })).toBeVisible();
    await expect(page.getByTestId('mask-weight-backdrop')).toBeVisible();

    await modes(page).getByRole('tab', { name: 'Presets' }).tap();
    await expect(page.getByTestId('mask-weight-backdrop')).toHaveCount(0);
    await expect(page.getByRole('slider', { name: 'Brush size' })).toHaveCount(0);
  });

  test('Done on an untouched Click to select returns to the tools', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await openMasks(page);
    await addFromSheet(page, page.getByRole('button', { name: 'All tools' }), 'Click to select');
    const tool = page.getByRole('region', { name: 'Click to select tool' });
    await tool.getByRole('button', { name: 'Done', exact: true }).tap();
    await expect(tool).toHaveCount(0);
    await expect(page.getByRole('region', { name: 'New mask' })).toBeVisible();
    expect(errors).toEqual([]);
  });

  test('leaving Masks or the photo ends click to select', async ({ page }) => {
    const assets = numberedAssets(3);
    await openMasks(page, { assets });
    const tool = page.getByRole('region', { name: 'Click to select tool' });
    const pill = page.locator('[data-photo-pill]');
    const arm = async () => {
      await addFromSheet(page, page.getByRole('button', { name: 'All tools' }), 'Click to select');
      await expect(tool).toBeVisible();
      await expect(pill).toContainText('Click to select');
    };

    await arm();
    await modes(page).getByRole('tab', { name: 'Develop' }).tap();
    await expect(pill).toHaveCount(0);
    await modes(page).getByRole('tab', { name: 'Masks' }).tap();
    await expect(page.getByRole('region', { name: 'New mask' })).toBeVisible();
    await expect(tool).toHaveCount(0);

    await arm();
    await page.getByRole('button', { name: /^Back/ }).tap();
    await tapCentre(page, page.locator(`[data-name="${assets[1]?.originalFileName}"]`));
    await page.getByRole('button', { name: 'Edit', exact: true }).tap();
    await expect(page).toHaveURL(new RegExp(`/assets/${assets[1]?.id}`));
    await modes(page).getByRole('tab', { name: 'Masks' }).tap();
    await expect(page.getByRole('region', { name: 'New mask' })).toBeVisible();
    await expect(tool).toHaveCount(0);
    await expect(pill).toHaveCount(0);
  });

  test('layers, shapes and adjustments are edited from the tray', async ({ page }) => {
    const saves: Array<Record<string, unknown>> = [];
    await openMasks(page, { onSave: (body) => saves.push(body) });

    await addFromSheet(page, page.getByRole('button', { name: 'All tools' }), 'Radial gradient');
    const tool = page.getByTestId('touch-shape-tool');
    await expect(tool).toContainText('Mask 1 · base shape');
    await tool.getByRole('button', { name: 'Done', exact: true }).tap();
    await expect(cards(page)).toHaveCount(1);
    await expect(cards(page).first()).toContainText('Mask 1');
    await expect(cards(page).first()).toContainText('1 shape');
    await expect(shapes(page).first()).toContainText('Base');
    await expect(page.getByText('1 of 8')).toBeVisible();

    await page.getByRole('button', { name: 'Subtract', exact: true }).tap();
    await expect(page.getByRole('dialog', { name: 'Subtract from “Mask 1”' })).toBeVisible();
    await sheet(page).getByRole('button', { name: 'Linear gradient', exact: true }).tap();
    await expect(tool).toContainText('Mask 1 · shape 2 of 2');
    await expect(tool.getByRole('radio', { name: 'Subtract' })).toBeChecked();
    await tool.getByRole('button', { name: 'Done', exact: true }).tap();
    await expect(shapes(page)).toHaveCount(2);
    await expect(shapes(page).nth(1)).toContainText('Subtract');

    await page.getByRole('button', { name: 'Linear gradient actions' }).tap();
    await sheet(page).getByRole('button', { name: 'Invert', exact: true }).tap();
    await expect(shapes(page).nth(1)).toContainText('Inverted');
    await expect.poll(() => savedLayers(saves)[0]?.components?.[1]?.invert).toBe(true);

    await page.getByRole('tab', { name: 'Adjust' }).tap();
    await expect(page.getByRole('slider', { name: 'Amount' })).toBeVisible();
    await page.getByRole('tab', { name: 'Shapes' }).tap();

    await page.getByRole('button', { name: 'Mask 1 actions' }).tap();
    await sheet(page).getByRole('button', { name: 'Duplicate', exact: true }).tap();
    await expect(cards(page)).toHaveCount(2);
    await page.getByRole('button', { name: 'Mask 1 actions' }).tap();
    await sheet(page).getByRole('button', { name: 'Delete', exact: true }).tap();
    await expect(cards(page)).toHaveCount(1);
    await expect.poll(() => savedLayers(saves).length).toBe(1);
  });

  test('masks keep the tray height of the other modes', async ({ page }) => {
    await openMasks(page);
    const tray = page.getByRole('region', { name: 'Adjustments' });
    await expect(tray).not.toHaveAttribute('data-snapping');
    const masks = (await tray.boundingBox())?.height;
    const detent = await tray.getAttribute('data-detent');
    await modes(page).getByRole('tab', { name: 'Develop' }).tap();
    await expect(tray).toHaveAttribute('data-detent', detent ?? '');
    await expect(tray).not.toHaveAttribute('data-snapping');
    expect((await tray.boundingBox())?.height).toBe(masks);
  });
});

test.describe('touch mask layers on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('the mask overlay follows the photo when the panel closes and opens', async ({ page }) => {
    await page.route('**/masks/generate', (route) =>
      route.fulfill(
        json({
          raster_id: 'r1',
          prob_raster_id: 'p1',
          width: 40,
          height: 80,
          model_id: 'ormbg',
          backend: 'cpu',
          elapsed_ms: 5
        })
      )
    );
    await openMasks(page, { previewBody: makePng(40, 80) });
    await addFromSheet(page, page.getByRole('button', { name: 'All tools' }), 'Subject');
    const overlay = page.getByTestId('mask-weight-backdrop');
    const photo = page.getByTestId('preview-image');
    await expect(overlay).toBeVisible();
    const offset = async (): Promise<number> => {
      const a = await overlay.boundingBox();
      const b = await photo.boundingBox();
      if (!a || !b) return Infinity;
      return Math.max(Math.abs(a.x - b.x), Math.abs(a.y - b.y), Math.abs(a.width - b.width));
    };
    await expect.poll(offset).toBeLessThan(1.5);

    let resting = JSON.stringify(await restingBox(photo));
    for (let round = 0; round < 2; round += 1) {
      await modes(page).getByRole('tab', { name: 'Masks' }).tap();
      await expect.poll(async () => JSON.stringify(await photo.boundingBox())).not.toBe(resting);
      resting = JSON.stringify(await restingBox(photo));
      await expect.poll(offset).toBeLessThan(1.5);
    }
  });

  test('the inspector stacks layers, shapes and adjustments in one scroll', async ({ page }) => {
    await openMasks(page);
    await addFromSheet(page, page.getByRole('button', { name: 'All tools' }), 'Radial gradient');
    await expect(shapes(page)).toHaveCount(1);
    await expect(page.getByRole('tablist', { name: 'Mask views' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Intersect', exact: true })).toBeVisible();
    await expect(page.getByRole('slider', { name: 'Amount' })).toBeAttached();
  });
});
