import { expect, test } from '@playwright/test';
import type { ExternalLibrary } from '../src/lib/api/libraries';
import { installMocks, json, settingsGroup } from './helpers';

const ID = '00000000-0000-4000-8000-0000000000a1';

function library(name: string, paths: ExternalLibrary['paths'], id = ID): ExternalLibrary {
  return { id, name, owner: 'Test User', mine: true, paths };
}

test('each library says how to make its folder ready', async ({ page }) => {
  await installMocks(page);
  let fixed = false;
  await page.route('**/api/libraries/check', (route) =>
    route.fulfill(
      json({
        listed: true,
        libraries: [
          library('Photo archive', [
            { path: '/mnt/photos', status: 'ready', free: 1_800_000_000_000 },
            fixed
              ? { path: '/mnt/old', status: 'ready', free: 5_000_000_000 }
              : { path: '/mnt/old', status: 'not_mounted' }
          ]),
          library(
            'Family',
            [
              {
                path: '/mnt/family',
                status: 'no_permission',
                folder: '1000:1000',
                process: '10001:10001'
              }
            ],
            `${ID.slice(0, -1)}2`
          )
        ]
      })
    )
  );
  await page.goto('/settings/administration#external-libraries');
  const group = settingsGroup(page, 'External libraries');

  await expect(group.getByText('Ready · 1.8 TB free')).toBeVisible();
  await expect(group.getByText('Not mounted', { exact: true })).toBeVisible();
  await expect(group.getByText('- /your/folder:/mnt/old')).toBeVisible();
  await expect(group.getByText('group_add: ["1000"]')).toBeVisible();
  await expect(group.getByRole('link', { name: 'Other ways to give access' })).toHaveAttribute(
    'href',
    /\/hosting\/external-libraries\/#permissions$/
  );

  fixed = true;
  await group.getByRole('button', { name: 'Check again' }).first().click();
  await expect(group.getByText('Ready · 5.0 GB free')).toBeVisible();
  await expect(group.getByText('Give immich-edit this folder')).toHaveCount(0);
});

test('libraries under one folder share one volume line', async ({ page }) => {
  await installMocks(page);
  const missing = { status: 'not_mounted' } as const;
  await page.route('**/api/libraries/check', (route) =>
    route.fulfill(
      json({
        listed: true,
        libraries: [
          library('Photos', [{ path: '/external/photos', ...missing }]),
          library('Videos', [{ path: '/external/videos', ...missing }], `${ID.slice(0, -1)}2`)
        ]
      })
    )
  );
  await page.goto('/settings/administration#external-libraries');
  const group = settingsGroup(page, 'External libraries');
  await expect(group.getByText('Not mounted', { exact: true })).toHaveCount(2);
  await expect(group.getByText('Give immich-edit these folders')).toHaveCount(1);
  await expect(group.getByText(/^- \/your\/folder:/)).toHaveText(['- /your/folder:/external']);
});

test('an empty library is confirmed once', async ({ page }) => {
  await installMocks(page);
  let confirmed = false;
  await page.route('**/api/libraries/**', (route) => {
    if (route.request().url().endsWith(`${ID}/confirm`)) {
      confirmed = true;
      return route.fulfill({ status: 204 });
    }
    const paths: ExternalLibrary['paths'] = confirmed
      ? [{ path: '/mnt/new', status: 'ready', free: 5_000_000_000 }]
      : [{ path: '/mnt/new', status: 'empty' }];
    return route.fulfill(json({ listed: true, libraries: [library('New', paths)] }));
  });
  await page.goto('/settings/administration#external-libraries');
  const group = settingsGroup(page, 'External libraries');

  await group.getByRole('button', { name: 'This is the right folder' }).click();
  await expect(group.getByText('Ready · 5.0 GB free')).toBeVisible();
  await expect(group.getByRole('button', { name: 'This is the right folder' })).toHaveCount(0);
});

test('a list Immich did not refresh is marked, and an empty one says so', async ({ page }) => {
  await installMocks(page);
  await page.goto('/settings/administration#external-libraries');
  const group = settingsGroup(page, 'External libraries');
  await expect(group.getByText('Immich has no external libraries')).toBeVisible();

  await page.route('**/api/libraries/check', (route) =>
    route.fulfill(json({ listed: false, libraries: [] }))
  );
  await group.getByRole('button', { name: 'Check again' }).click();
  await expect(group.getByText('may be out of date')).toBeVisible();
});
