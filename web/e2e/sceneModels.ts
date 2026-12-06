import type { Page } from '@playwright/test';
import { json } from './helpers';

export const SCENE_GROUPS = [
  { id: 'landscape', name: 'Landscape' },
  { id: 'plants', name: 'Plants' },
  { id: 'buildings', name: 'Buildings & streets' },
  { id: 'people', name: 'People, animals & vehicles' }
];

export const SCENE_CLASSES = [
  { id: 'sky', name: 'Sky', group: 'landscape', available: true },
  { id: 'water', name: 'Water', group: 'landscape', available: true },
  { id: 'snow', name: 'Snow', group: 'landscape', available: true },
  { id: 'tree', name: 'Trees', group: 'plants', available: true },
  { id: 'flower', name: 'Flowers', group: 'plants', available: true },
  { id: 'building', name: 'Buildings', group: 'buildings', available: true },
  { id: 'wall', name: 'Walls', group: 'buildings', available: true },
  { id: 'pavement', name: 'Pavement', group: 'buildings', available: true },
  { id: 'bridge', name: 'Bridge', group: 'buildings', available: false },
  { id: 'person', name: 'People', group: 'people', available: true },
  { id: 'animals', name: 'Animals', group: 'people', available: true },
  { id: 'vehicles', name: 'Vehicles', group: 'people', available: true }
];

export const SCENE_CATALOG = {
  runtime: 'cpu',
  enabled: true,
  models: [
    { id: 'ormbg', kind: 'subject', installed: true },
    { id: 'skyseg', kind: 'sky', installed: true },
    { id: 'eomt_s_coco', kind: 'semantic', installed: true }
  ],
  active: { subject: 'ormbg', sky: 'skyseg', semantic: 'eomt_s_coco' },
  semantic_classes: SCENE_CLASSES,
  semantic_groups: SCENE_GROUPS
};

export async function mockSceneGenerate(page: Page): Promise<string[]> {
  const classes: string[] = [];
  await page.route('**/api/assets/*/masks/generate', (route) => {
    classes.push((route.request().postDataJSON() as { class?: string }).class ?? '');
    return route.fulfill(
      json({
        raster_id: `scene-${classes.length}`,
        prob_raster_id: `scene-prob-${classes.length}`,
        width: 60,
        height: 40,
        model_id: 'eomt_s_coco',
        backend: 'cpu',
        elapsed_ms: 1
      })
    );
  });
  await page.route('**/api/rasters/*', (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/octet-stream',
      headers: { 'x-raster-width': '60', 'x-raster-height': '40' },
      body: Buffer.alloc(60 * 40, 255)
    })
  );
  return classes;
}
