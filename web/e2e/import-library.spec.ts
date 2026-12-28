import { expect, test, type Page, type TestInfo } from '@playwright/test';
import type { ExternalLibrary } from '../src/lib/api/libraries';
import { installMocks } from './helpers';
import {
  chooseCard,
  ImportMock,
  makeCard,
  type CardPhoto,
  type ImportMockOptions
} from './importMocks';

const PHOTOS: CardPhoto[] = [
  { path: 'DCIM/100CANON/IMG_0001.JPG', taken: '2026-12-22T10:00:00', hue: 210 },
  { path: 'DCIM/100CANON/IMG_0002.JPG', taken: '2026-12-22T09:00:00', hue: 20 },
  { path: 'DCIM/101CANON/IMG_0003.JPG', taken: '2026-12-21T15:00:00', hue: 300 }
];
const ID = '00000000-0000-4000-8000-0000000000a1';
const FOLDERS = [
  '/mnt/photos/2025',
  '/mnt/photos/Norway/Bergen 2025',
  '/mnt/photos/Norway/Svalbard'
];
const READY = { path: '/mnt/photos', status: 'ready', free: 1_800_000_000_000 } as const;

function archive(...paths: ExternalLibrary['paths']): ExternalLibrary {
  return { id: ID, name: 'Photo archive', owner: 'Test User', mine: true, paths };
}

async function toLibrary(page: Page, info: TestInfo, opts: ImportMockOptions): Promise<ImportMock> {
  const mock = new ImportMock({ folders: FOLDERS, ...opts });
  await installMocks(page);
  await mock.install(page);
  await page.goto('/import');
  const card = info.outputPath('EOS_DIGITAL');
  await makeCard(page, card, PHOTOS);
  await chooseCard(page, card, 'Choose folder');
  await expect(page.getByText('3 of 3 selected')).toBeVisible();
  await page.getByRole('radio', { name: 'External library' }).click();
  return mock;
}

test('photos go to a new folder of an external library', async ({ page }, info) => {
  const mock = await toLibrary(page, info, { libraries: [archive(READY)] });
  mock.found = false;
  const tree = page.getByRole('list', { name: 'Folders photos go to' });
  await expect(tree.getByRole('listitem')).toHaveText([
    'Photo archive',
    '2026 New',
    '2026-12-21 New 1',
    '2026-12-22 New 2'
  ]);
  await expect(page.getByText('To Photo archive', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Folder: Photo archive' }).click();
  await page.getByRole('button', { name: 'Open Norway' }).click();
  await expect(page.getByRole('button', { name: 'Svalbard' })).toBeVisible();
  await page.getByRole('button', { name: 'Norway', exact: true }).click();
  await page.getByRole('button', { name: 'New folder' }).click();
  await page.getByLabel('Name of the new folder').fill('Lofoten');
  await page.getByLabel('Name of the new folder').press('Enter');
  await expect(page.getByRole('button', { name: 'Lofoten' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
  await page.getByRole('button', { name: 'Use folder' }).click();
  await expect(page.getByText('To Photo archive › Norway › Lofoten')).toBeVisible();
  await page.getByRole('combobox', { name: 'Organize' }).click();
  await page.getByRole('option', { name: 'Same folders' }).click();
  await expect(tree.getByRole('listitem')).toHaveText([
    'Lofoten New',
    'DCIM New',
    '100CANON New 2',
    '101CANON New 1'
  ]);

  await page.getByRole('button', { name: 'Import 3', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Import finished' })).toBeVisible();
  await expect(page.getByText('Waiting for Immich to find 3 files.')).toBeVisible();
  await expect(page.getByRole('link', { name: 'Show photos' })).toHaveCount(0);
  expect(mock.bodies[0]?.options.destination).toEqual({
    library: ID,
    root: '/mnt/photos',
    folder: 'Norway/Lofoten',
    organize: 'card',
    date_folders: '{yyyy}/{yyyy}-{mm}-{dd}'
  });
  mock.found = true;
  await expect(page.getByText('Waiting for Immich')).toHaveCount(0, { timeout: 8000 });
  await expect(page.getByRole('link', { name: 'Show photos' })).toBeVisible();
});

test('a library that is not ready says what to fix', async ({ page }, info) => {
  const mock = await toLibrary(page, info, {
    libraries: [archive({ path: '/external/videos/DJI Pocket 4', status: 'not_mounted' })]
  });
  const badge = page.getByText('Not mounted', { exact: true });
  expect((await badge.boundingBox())!.height).toBeLessThan(28);
  await expect(page.getByText('No external library is ready yet.')).toBeVisible();
  await expect(page.getByText('- /your/folder:/external/videos/DJI Pocket 4')).toBeVisible();
  await expect(page.getByText('Choose a destination to import')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Import 3', exact: true })).toBeDisabled();
  await expect(page.getByRole('link', { name: 'Open settings' })).toHaveAttribute(
    'href',
    '/settings/administration#external-libraries'
  );

  mock.libraries = [
    archive(
      { path: '/external/videos/DJI Pocket 4', status: 'not_mounted' },
      { path: '/external/photos', status: 'not_mounted' }
    )
  ];
  await page.getByRole('button', { name: 'Check again' }).click();
  await expect(page.getByText('/external/photos', { exact: true })).toBeVisible();
  await expect(page.getByText(/^- \/your\/folder:/)).toHaveText(['- /your/folder:/external']);
  await expect(badge).toHaveCount(1);

  mock.libraries = [archive(READY)];
  await page.getByRole('button', { name: 'Check again' }).click();
  await expect(page.getByRole('button', { name: 'Folder: Photo archive' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Import 3', exact: true })).toBeEnabled();

  await page.getByRole('radio', { name: 'Immich', exact: true }).click();
  await expect(page.getByText('To your Immich library')).toBeVisible();
});

test('a full disk or an excluded folder stops the import', async ({ page }, info) => {
  await toLibrary(page, info, {
    libraries: [archive({ ...READY, free: 1000 })],
    excludes: '**/Raw/**'
  });
  await expect(page.getByText('Not enough room in Photo archive.')).toBeVisible();
  await expect(page.getByText('Immich would leave these photos out.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Import 3', exact: true })).toBeDisabled();
});

test('a destination that could not be checked is asked for again', async ({ page }, info) => {
  const mock = await toLibrary(page, info, { libraries: [archive(READY)] });
  const start = page.getByRole('button', { name: 'Import 3', exact: true });
  const tree = page.getByRole('list', { name: 'Folders photos go to' });
  await expect(tree.getByRole('listitem')).toHaveCount(4);
  await expect(start).toBeEnabled();
  mock.layoutFails = true;
  await page.getByRole('combobox', { name: 'Organize' }).click();
  await page.getByRole('option', { name: 'One folder' }).click();
  const again = page.getByRole('button', { name: 'Try again' });
  await expect(again).toBeVisible();
  await expect(start).toBeDisabled();
  mock.layoutFails = false;
  await again.click();
  await expect(again).toHaveCount(0);
  await expect(tree.getByRole('listitem')).toHaveText(['Photo archive 3']);
  await expect(start).toBeEnabled();
});

test('a preset with a library that is gone asks for another', async ({ page }, info) => {
  const mock = await toLibrary(page, info, { libraries: [archive(READY)] });
  await page.evaluate(
    (destination) =>
      fetch('/api/preferences', {
        method: 'PATCH',
        body: JSON.stringify({
          import_presets: [
            {
              id: destination.library,
              name: 'Norway trip',
              options: {
                album_ids: [],
                tag_ids: [],
                preset: null,
                filename_template: null,
                pairs: 'stack',
                creator: null,
                copyright: null,
                destination
              }
            }
          ]
        })
      }),
    { library: ID, root: '/mnt/photos', folder: 'Norway', organize: 'flat', date_folders: '{yyyy}' }
  );
  const family = { ...archive({ ...READY, path: '/mnt/family' }), id: ID.replace('a1', 'b2') };
  mock.libraries = [{ ...family, name: 'Family' }];
  await page.reload();
  await chooseCard(page, info.outputPath('EOS_DIGITAL'), 'Choose folder');
  await page.getByRole('button', { name: 'Import preset: No preset' }).click();
  await page.getByRole('button', { name: /^Norway trip/ }).click();
  const start = page.getByRole('button', { name: 'Import 3', exact: true });
  await expect(page.getByText('Choose a destination to import')).toBeVisible();
  await expect(start).toBeDisabled();
  await page.getByRole('combobox', { name: 'Library' }).click();
  await page.getByRole('option', { name: 'Family' }).click();
  await expect(page.getByText('To Family', { exact: true })).toBeVisible();
  await expect(start).toBeEnabled();
});
