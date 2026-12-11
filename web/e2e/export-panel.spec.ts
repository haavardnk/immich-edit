import { expect, test, type Page } from '@playwright/test';
import {
  JPEG_BLOB,
  gotoAsset,
  installMocks,
  presetMenuTrigger,
  recordViewPreviews,
  type PreviewRequest
} from './helpers';
import { openBulkExport } from './browse';
import { settleAnimations } from './animations';
import { openExportTab } from './exportSections';

function exportedFile(page: Page) {
  return page.getByRole('group', { name: 'Exported file' });
}

async function unfold(page: Page, section: string): Promise<void> {
  await page.getByRole('button', { name: new RegExp(`^${section}`) }).click();
}

test('a failed download export offers a retry beside the button', async ({ page }) => {
  let failures = 1;
  await installMocks(page, {
    onExport: async (route) => {
      if (failures-- > 0) return route.fulfill({ status: 500, body: '{}' });
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: { 'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"' },
        body: JPEG_BLOB
      });
    }
  });
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('button', { name: /Export JPEG/ }).click();
  const panel = page.getByRole('tabpanel');
  await expect(panel.getByText(/^Export failed/)).toBeVisible();

  await panel.getByRole('button', { name: 'Retry' }).click();
  await expect(exportedFile(page)).toContainText('IMG_0001_edit.jpg');
  await expect(panel.getByText(/^Export failed/)).toBeHidden();
});

test('a download lists the metadata it could not copy', async ({ page }) => {
  await installMocks(page, {
    onExport: (route) =>
      route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: {
          'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"',
          'x-export-warnings': JSON.stringify([
            'Metadata not copied: no readable EXIF in the original'
          ])
        },
        body: JPEG_BLOB
      })
  });
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('button', { name: /Export JPEG/ }).click();
  const panel = page.getByRole('tabpanel');
  await expect(exportedFile(page)).toContainText('IMG_0001_edit.jpg');
  await expect(
    panel.getByText('Metadata not copied: no readable EXIF in the original')
  ).toBeVisible();
});

test('export settings start from the app defaults after a reload', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: 'AVIF' }).click();
  await expect(page.getByRole('button', { name: /Export AVIF/ })).toBeVisible();

  await page.reload();
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await expect(page.getByRole('button', { name: /Export JPEG/ })).toBeVisible();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: No preset');
});

test('a download is named by the filename template', async ({ page }) => {
  const templates: Array<string | null> = [];
  await installMocks(page, {
    onExport: (route) => {
      const request = route.request();
      templates.push(
        new URL(request.url()).searchParams.get('filename_template') ??
          (request.postDataJSON() as { filename_template?: string } | null)?.filename_template ??
          null
      );
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: {
          'content-disposition': `attachment; filename="2024-01-01_IMG_0001.jpg"; filename*=UTF-8''2024-01-01_IMG_0001.jpg`
        },
        body: JPEG_BLOB
      });
    }
  });
  await gotoAsset(page);
  await openExportTab(page);

  const field = page.getByLabel('Filename', { exact: true });
  await expect(field).toHaveValue('{name}_edit');
  await expect(page.getByText('IMG_0001_edit.jpg', { exact: true })).toBeVisible();

  await field.fill('{name');
  await expect(page.getByText('Filename template has an unmatched {')).toBeVisible();
  await expect(page.getByRole('button', { name: /Export JPEG/ })).toBeDisabled();

  await field.fill('{date}_{name}');
  await page.getByRole('button', { name: /Export JPEG/ }).click();
  await expect(exportedFile(page)).toContainText('Ready, not saved yet');
  const downloadPromise = page.waitForEvent('download');
  await exportedFile(page).getByRole('button', { name: 'Save' }).click();
  expect((await downloadPromise).suggestedFilename()).toBe('2024-01-01_IMG_0001.jpg');
  expect(templates).toEqual(['{date}_{name}']);
  await expect(exportedFile(page)).toContainText('2024-01-01_IMG_0001.jpg');
  await expect(exportedFile(page)).toContainText('Saved');
});

test('filename token chips insert at the caret', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Export', exact: true }).press('Enter');
  await page.getByRole('button', { name: /^Name/ }).press('Enter');

  const field = page.getByLabel('Filename', { exact: true });
  const caret = (at: number) =>
    field.evaluate((el: HTMLInputElement, to) => el.setSelectionRange(to, to), at);
  await field.fill('_{name}');
  await caret(0);
  await page.keyboard.press('Tab');
  const name = page.getByRole('button', { name: 'Insert {name}, Original name' });
  await expect(name).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(field).toHaveValue('{name}_{name}');
  await expect(name).toBeFocused();

  await field.focus();
  await caret(13);
  await page.getByRole('button', { name: 'Insert {date}, Capture date' }).click();
  await expect(field).toHaveValue('{name}_{name}{date}');
  await expect(field).toBeFocused();
  await page.keyboard.type('x');
  await expect(field).toHaveValue('{name}_{name}{date}x');

  const chips = page.getByRole('group', { name: 'Filename tokens' }).getByRole('button');
  await expect(chips).toHaveText(['{name}', '{date}', '{seq}', '{preset}']);
  const rows = new Set(
    await chips.evaluateAll((all) => all.map((chip) => chip.getBoundingClientRect().top))
  );
  expect(rows.size).toBe(1);
  const fieldBox = await field.boundingBox();
  const chipBox = await chips.first().boundingBox();
  expect(Math.abs((chipBox?.x ?? 0) - (fieldBox?.x ?? -100))).toBeLessThan(2);
  await name.hover();
  await expect(page.locator('[data-tooltip-content]', { hasText: 'Original name' })).toBeVisible();
});

test('a download carries the resize settings', async ({ page }) => {
  const sent: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    onExport: (route) => {
      const request = route.request();
      const query = Object.fromEntries(new URL(request.url()).searchParams);
      sent.push(
        request.method() === 'POST' ? (request.postDataJSON() as Record<string, unknown>) : query
      );
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: { 'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"' },
        body: JPEG_BLOB
      });
    }
  });
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('combobox', { name: 'Resize' }).click();
  await page.getByRole('option', { name: 'Dimensions' }).click();
  const width = page.getByRole('spinbutton', { name: 'Width' });
  const height = page.getByRole('spinbutton', { name: 'Height' });
  await expect(width).toHaveValue('6000');
  await expect(height).toHaveValue('4000');
  const exportButton = page.getByRole('button', { name: /Export JPEG/ });

  await width.fill('0');
  await expect(page.getByText('Enter whole pixels from 1 to 65535')).toBeVisible();
  await expect(exportButton).toBeDisabled();

  await width.fill('1600');
  await expect(height).toHaveValue('1067');
  await expect(page.getByText('1600 × 1067 px')).toBeVisible();
  await height.fill('500');
  await expect(width).toHaveValue('750');
  const dontEnlarge = page.getByRole('checkbox', { name: "Don't enlarge" });
  await expect(dontEnlarge).toBeChecked();
  await dontEnlarge.click();
  await exportButton.click();
  await expect(exportedFile(page)).toContainText('750 × 500');
  expect(
    ['resize_mode', 'resize_width', 'resize_height', 'resize_enlarge'].map((key) =>
      String(sent[0]?.[key])
    )
  ).toEqual(['dimensions', '750', '500', 'true']);

  await page.getByRole('combobox', { name: 'Resize' }).click();
  await page.getByRole('option', { name: 'Megapixels' }).click();
  await page.getByRole('spinbutton', { name: 'Megapixels' }).fill('6');
  await expect(page.getByText('3000 × 2000 px')).toBeVisible();
});

test('a download carries the metadata choice', async ({ page }) => {
  const sent: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    onExport: (route) => {
      const request = route.request();
      const query = Object.fromEntries(new URL(request.url()).searchParams);
      sent.push(
        request.method() === 'POST' ? (request.postDataJSON() as Record<string, unknown>) : query
      );
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: { 'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"' },
        body: JPEG_BLOB
      });
    }
  });
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('combobox', { name: 'Metadata' }).click();
  await page.getByRole('option', { name: 'All but location' }).click();
  await page.getByRole('button', { name: /Export JPEG/ }).click();
  await expect(exportedFile(page)).toBeVisible();
  expect(sent[0]?.metadata).toBe('no-location');
  expect(sent[0]).not.toHaveProperty('include_exif');
});

test('a download carries a wide colour space, and ProPhoto only goes out at 16 bits', async ({
  page
}) => {
  const sent: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    onExport: (route) => {
      const request = route.request();
      const query = Object.fromEntries(new URL(request.url()).searchParams);
      sent.push(
        request.method() === 'POST' ? (request.postDataJSON() as Record<string, unknown>) : query
      );
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: { 'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"' },
        body: JPEG_BLOB
      });
    }
  });
  await gotoAsset(page);
  await openExportTab(page);
  const space = page.getByRole('combobox', { name: 'Color space' });

  await space.click();
  await expect(page.getByRole('option', { name: 'ProPhoto RGB (16-bit)' })).toHaveAttribute(
    'data-disabled'
  );
  await page.getByRole('option', { name: 'Adobe RGB' }).click();
  await page.getByRole('button', { name: /Export JPEG/ }).click();
  await expect(exportedFile(page)).toBeVisible();
  expect(sent[0]?.color_space).toBe('adobergb');

  await page.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: 'PNG' }).click();
  await space.click();
  await page.getByRole('option', { name: 'ProPhoto RGB', exact: true }).click();
  await expect(page.getByRole('combobox', { name: 'Bit depth' })).toHaveText('16-bit');
  await page.getByRole('button', { name: /Export PNG/ }).click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]).toMatchObject({ color_space: 'prophoto', bit_depth: '16' });
});

test('a download carries the output sharpening settings', async ({ page }) => {
  const sent: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    onExport: (route) => {
      const request = route.request();
      const query = Object.fromEntries(new URL(request.url()).searchParams);
      sent.push(
        request.method() === 'POST' ? (request.postDataJSON() as Record<string, unknown>) : query
      );
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: { 'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"' },
        body: JPEG_BLOB
      });
    }
  });
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('combobox', { name: 'Sharpen', exact: true }).click();
  await page.getByRole('option', { name: 'Matte paper' }).click();
  await page.getByRole('combobox', { name: 'Amount', exact: true }).click();
  await page.getByRole('option', { name: 'High' }).click();
  const ppi = page.getByLabel('Print PPI');
  await expect(ppi).toHaveValue('300');
  const exportButton = page.getByRole('button', { name: /Export JPEG/ });

  await ppi.fill('40');
  await expect(page.getByText('Enter a whole number from 72 to 1200')).toBeVisible();
  await expect(exportButton).toBeDisabled();

  await ppi.fill('240');
  await exportButton.click();
  await expect(exportedFile(page)).toBeVisible();
  expect(
    ['output_sharpen_media', 'output_sharpen_amount', 'output_sharpen_ppi'].map((key) =>
      String(sent[0]?.[key])
    )
  ).toEqual(['matte', 'high', '240']);

  await page.getByRole('combobox', { name: 'Sharpen', exact: true }).click();
  await page.getByRole('option', { name: 'Screen' }).click();
  await expect(ppi).toBeHidden();
  await exportButton.click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]?.output_sharpen_media).toBe('screen');
  expect(sent[1]).not.toHaveProperty('output_sharpen_ppi');
});

test('every export option label fits on one line', async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem('immich-edit:editorUi', JSON.stringify({ inspectorWidth: 320 }))
  );
  await installMocks(page);
  await gotoAsset(page);
  await openExportTab(page);
  await page.getByRole('radio', { name: 'To Immich' }).click();
  await page.getByRole('combobox', { name: 'Resize' }).click();
  await page.getByRole('option', { name: 'Dimensions' }).click();
  await page.getByRole('combobox', { name: 'Sharpen', exact: true }).click();
  await page.getByRole('option', { name: 'Matte paper' }).click();
  await expect(page.getByLabel('Print PPI')).toBeVisible();

  const labels = page.getByRole('tabpanel').locator('label, .editor-compact-label');
  const lines = await labels.evaluateAll((nodes) =>
    nodes
      .filter((node) => node.getClientRects().length > 0)
      .map((node) => {
        const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
        const range = document.createRange();
        const tops: number[] = [];
        for (let text = walker.nextNode(); text; text = walker.nextNode()) {
          if (!text.textContent?.trim()) continue;
          range.selectNodeContents(text);
          tops.push(...[...range.getClientRects()].map((rect) => rect.top));
        }
        tops.sort((a, b) => a - b);
        const count = tops.filter((top, i) => i === 0 || top - (tops[i - 1] ?? top) > 4).length;
        return [node.textContent?.trim(), count] as const;
      })
  );
  expect(lines.length).toBeGreaterThan(8);
  expect(lines.filter(([, count]) => count > 1)).toEqual([]);
});

test('a download carries the chosen watermark', async ({ page }) => {
  const sent: Array<Record<string, unknown>> = [];
  await page.addInitScript(() =>
    localStorage.setItem('immich-edit:editorUi', JSON.stringify({ inspectorWidth: 320 }))
  );
  await installMocks(page, {
    watermarks: [
      {
        id: 'wm-signature',
        name: 'Signature',
        width: 64,
        height: 32,
        size: 10,
        created_at: '2024-01-01T00:00:00Z'
      }
    ],
    onExport: (route) => {
      const request = route.request();
      const query = Object.fromEntries(new URL(request.url()).searchParams);
      sent.push(
        request.method() === 'POST' ? (request.postDataJSON() as Record<string, unknown>) : query
      );
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: { 'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"' },
        body: JPEG_BLOB
      });
    }
  });
  await gotoAsset(page);
  await openExportTab(page);
  const exportButton = page.getByRole('button', { name: /Export JPEG/ });
  const tiles = page.getByRole('radiogroup', { name: 'Watermark' });

  await expect(tiles.getByRole('radio', { name: 'None' })).toBeChecked();
  await expect(page.getByTestId('watermark-preview')).toHaveCount(0);
  await tiles.getByRole('radio', { name: 'Signature' }).click();
  await expect(page.getByTestId('watermark-preview')).toBeVisible();
  await page.getByRole('slider', { name: 'Watermark opacity' }).fill('50');
  await expect(page.getByTestId('watermark-preview')).toHaveCSS('opacity', '0.5');
  const topLeft = page.getByRole('button', { name: 'Top left' });
  await topLeft.click();
  await expect(topLeft).toHaveAttribute('aria-pressed', 'true');
  await exportButton.click();
  await expect(exportedFile(page)).toBeVisible();
  expect(
    [
      'watermark_id',
      'watermark_size',
      'watermark_opacity',
      'watermark_anchor',
      'watermark_inset'
    ].map((key) => String(sent[0]?.[key]))
  ).toEqual(['wm-signature', '0.2', '0.5', 'top_left', '0.03']);
  await expect(page.getByRole('button', { name: /^Watermark/ })).toContainText(
    'Signature · 20% · Top left'
  );
  const watermark = page.getByRole('button', { name: /^Watermark/ });
  await watermark.click();
  await expect(page.getByTestId('watermark-preview')).toHaveCount(0);
  await watermark.click();

  await page.locator('input[type="file"][accept="image/png"]').setInputFiles({
    name: 'logo.png',
    mimeType: 'image/png',
    buffer: Buffer.from([0x89, 0x50, 0x4e, 0x47])
  });
  await expect(tiles.getByRole('radio', { name: 'logo' })).toBeChecked();
  await page.getByRole('button', { name: 'Delete watermark', exact: true }).click();
  await page.getByRole('button', { name: 'Confirm delete watermark' }).click();
  await expect(tiles.getByRole('radio', { name: 'None' })).toBeChecked();
  await expect(tiles.getByRole('radio', { name: 'logo' })).toHaveCount(0);
  await expect(page.getByRole('slider', { name: 'Watermark size' })).toBeHidden();
  await exportButton.click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]).not.toHaveProperty('watermark_id');
});

test('changing the export colour space re-proofs the preview', async ({ page }) => {
  const previews: PreviewRequest[] = [];
  await installMocks(page, { onPreview: recordViewPreviews(previews) });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('checkbox', { name: 'Soft proof' }).check();
  await page.keyboard.press('Escape');
  await expect.poll(() => previews.at(-1)?.proof_color_space).toBe('srgb');
  await expect(page.getByText(/^Soft proofing/)).toHaveCount(0);

  await openExportTab(page);
  await page.getByRole('combobox', { name: 'Color space' }).click();
  await page.getByRole('option', { name: 'Display P3' }).click();
  await expect.poll(() => previews.at(-1)?.proof_color_space).toBe('displayp3');
});

test('export options sit in the same sections in the editor and the bulk dialog', async ({
  page
}) => {
  const titles = ['File', 'Size', 'Watermark', 'Name'];
  await installMocks(page);
  await gotoAsset(page);
  await openExportTab(page);
  const panel = page.getByRole('tabpanel');
  const headings = panel.locator(
    '[role="region"] [data-collapsible-trigger] > span[id], section[aria-labelledby] > h3'
  );
  await expect(headings).toHaveText(titles);
  await expect(panel.getByRole('region', { name: 'Size' })).toContainText('6000 × 4000 px');
  await page.getByRole('radio', { name: 'To Immich' }).click();
  await expect(headings).toHaveText([...titles, 'Immich']);
  await expect(
    panel.getByRole('region', { name: 'Immich' }).getByLabel('Add album…')
  ).toBeVisible();

  await page.goto('/photos');
  await page.getByRole('button', { name: 'Select', exact: true }).click();
  const bulk = await openBulkExport(page);
  await bulk.getByRole('radio', { name: 'To Immich' }).click();
  await expect(
    bulk.locator(
      '[role="region"] [data-collapsible-trigger] > span[id], section[aria-labelledby] > h3'
    )
  ).toHaveText([...titles, 'Immich']);
  await expect(presetMenuTrigger(bulk)).toBeVisible();
});

test('an export preset saves and restores the export settings', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: 'AVIF' }).click();
  await presetMenuTrigger(page).click();
  await page.getByRole('button', { name: 'Save as new preset…' }).click();
  await page.getByRole('textbox', { name: 'New preset name' }).fill('Web AVIF');
  await page.getByRole('button', { name: 'Save name' }).click();
  await expect(page.getByRole('button', { name: 'Web AVIF', exact: true })).toBeVisible();
  await page.keyboard.press('Escape');

  await page.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: 'PNG' }).click();
  await expect(page.getByRole('button', { name: /Export PNG/ })).toBeVisible();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Web AVIF, Edited');

  await presetMenuTrigger(page).click();
  await page.getByRole('button', { name: 'Web AVIF', exact: true }).click();
  await expect(page.getByRole('button', { name: /Export AVIF/ })).toBeVisible();

  await presetMenuTrigger(page).click();
  await page.getByRole('button', { name: 'Actions for Web AVIF' }).click();
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('button', { name: 'Confirm delete Web AVIF' }).click();
  await expect(page.getByText('No saved presets')).toBeVisible();
  await settleAnimations(page);
  await expect(page.getByRole('button', { name: 'Save as new preset…' })).toBeFocused();
});

test('an export waits on a result card that saves and copies beside the folded form', async ({
  page,
  context
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await installMocks(page);
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Export', exact: true }).click();

  await page.getByRole('button', { name: /Export JPEG/ }).click();
  const file = exportedFile(page);
  await expect(file).toContainText('IMG_0001_edit.jpg');
  await expect(file).toContainText('6000 × 4000');
  await expect(file).toContainText(/JPEG · sRGB · rendered/);
  await expect(file).toContainText('Ready, not saved yet');
  await expect(page.getByRole('button', { name: /^File/ })).toContainText(
    'JPEG · Quality 90 · sRGB · Metadata All'
  );
  await expect(page.getByRole('button', { name: /^Name/ })).toContainText('{name}_edit');
  await expect(page.getByRole('combobox', { name: 'Format' })).toBeHidden();
  await unfold(page, 'File');
  await expect(page.getByRole('combobox', { name: 'Format' })).toBeVisible();

  await file.getByRole('button', { name: 'Copy image' }).click();
  await expect(page.getByText('Image copied')).toBeVisible();
  const types = await page.evaluate(async () => (await navigator.clipboard.read())[0]?.types);
  expect(types).toEqual(['image/png']);

  const downloadPromise = page.waitForEvent('download');
  await file.getByRole('button', { name: 'Save' }).click();
  expect((await downloadPromise).suggestedFilename()).toBe('IMG_0001_edit.jpg');
  await expect(file).toContainText('Saved');

  await page.getByRole('tab', { name: 'Develop', exact: true }).click();
  await page.getByRole('slider', { name: 'Exposure', exact: true }).focus();
  await page.keyboard.press('ArrowRight');
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await expect(file).toBeHidden();
});

test('saving automatically downloads each export at once on this device', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await openExportTab(page);

  const automatic = page.getByRole('checkbox', { name: 'Save automatically' });
  await automatic.click();
  const downloadPromise = page.waitForEvent('download');
  await page.getByRole('button', { name: /Export JPEG/ }).click();
  expect((await downloadPromise).suggestedFilename()).toBe('IMG_0001_edit.jpg');
  await expect(exportedFile(page)).toContainText('Saved');

  await page.goto('/settings/preferences#save-automatically');
  const setting = page.getByRole('switch', { name: 'Save exports automatically' });
  await expect(setting).toBeChecked();
  await setting.click();
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await expect(automatic).not.toBeChecked();
});

test('a rendered file shares through the device share sheet', async ({ page }) => {
  await page.addInitScript(() => {
    const shared: string[] = [];
    Object.assign(window, { shared });
    navigator.canShare = () => true;
    navigator.share = async (data?: ShareData) => {
      shared.push(...(data?.files ?? []).map((file) => file.name));
    };
  });
  await installMocks(page);
  await gotoAsset(page);
  await openExportTab(page);

  await page.getByRole('button', { name: /Export JPEG/ }).click();
  await exportedFile(page).getByRole('button', { name: 'Share' }).click();
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { shared: string[] }).shared))
    .toEqual(['IMG_0001_edit.jpg']);
});

test('a rejected watermark import shows its file and reason until dismissed', async ({ page }) => {
  await installMocks(page);
  await page.route('**/api/watermarks?name=*', (route) =>
    route.fulfill({
      status: 400,
      contentType: 'application/json',
      body: JSON.stringify({
        code: 'invalid_watermark',
        message: 'unsupported: watermark is 6000x2000; the longest side may be at most 4096 px'
      })
    })
  );
  await gotoAsset(page);
  await openExportTab(page);

  await page.locator('input[type="file"][accept="image/png"]').setInputFiles({
    name: 'studio-banner.png',
    mimeType: 'image/png',
    buffer: Buffer.from([0x89, 0x50, 0x4e, 0x47])
  });
  const error = page.getByRole('alert').filter({ hasText: 'studio-banner.png' });
  await expect(error).toContainText(
    'Invalid watermark: unsupported: watermark is 6000x2000; the longest side may be at most 4096 px'
  );
  await expect(
    page.getByRole('radiogroup', { name: 'Watermark' }).getByRole('radio', { name: 'None' })
  ).toBeChecked();
  await error.getByRole('button', { name: 'Dismiss watermark error' }).click();
  await expect(error).toBeHidden();
});
