import type { Page } from '@playwright/test';
import { json } from './helpers';

export const SCENE_GROUPS = [
  { id: 'landscape', name: 'Landscape' },
  { id: 'plants', name: 'Plants' },
  { id: 'buildings', name: 'Buildings & streets' },
  { id: 'animals', name: 'Animals & vehicles' }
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
  { id: 'person', name: 'People', group: null, available: true },
  { id: 'animals', name: 'Animals', group: 'animals', available: true },
  { id: 'vehicles', name: 'Vehicles', group: 'animals', available: true }
];

export const PART_GROUPS = [
  { id: 'face', name: 'Face' },
  { id: 'body', name: 'Body' },
  { id: 'clothing', name: 'Clothing' }
];

export const PARTS = [
  { id: 'face', name: 'Face', group: 'face' },
  { id: 'face_skin', name: 'Face skin', group: 'face' },
  { id: 'eyes', name: 'Eyes', group: 'face' },
  { id: 'iris', name: 'Iris', group: 'face' },
  { id: 'eyebrows', name: 'Eyebrows', group: 'face' },
  { id: 'lips', name: 'Lips', group: 'face' },
  { id: 'teeth', name: 'Teeth', group: 'face' },
  { id: 'mouth', name: 'Mouth', group: 'face' },
  { id: 'skin', name: 'Skin', group: 'body' },
  { id: 'hair', name: 'Hair', group: 'body' },
  { id: 'hands', name: 'Hands', group: 'body' },
  { id: 'clothing', name: 'All clothing', group: 'clothing' },
  { id: 'upper_clothing', name: 'Upper body', group: 'clothing' },
  { id: 'lower_clothing', name: 'Lower body', group: 'clothing' },
  { id: 'shoes', name: 'Shoes', group: 'clothing' }
];

export const LICENCE_URL = 'https://huggingface.co/jessolmstead/greycard-sam3/blob/main/LICENSE';

export const SAM3_PARTS_MODEL = {
  id: 'sam3_parts',
  name: 'SAM 3',
  kind: 'parts',
  tier: 'optional',
  license: 'SAM License',
  licence_url: LICENCE_URL as string | null,
  licence_terms:
    "This model is under Meta's SAM License, not an open-source licence. Whoever downloads it agrees to its terms, including trade-control and sanctions rules." as
      string | null,
  requires_acceptance: true,
  gpu_only: true,
  source: 'jessolmstead/greycard-sam3',
  notes: 'Masks faces, skin, hair, eyes, lips, teeth, hands and clothing.',
  size_bytes: 1_039_142_186,
  file_count: 3,
  input_edge: 1008,
  gpu_ms: 1320,
  gpu_mb: 2460,
  cpu_ms: 8900,
  cpu_mb: 7500,
  installed: false,
  installing: false,
  progress_bytes: 0,
  install_error: null as string | null
};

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
  semantic_groups: SCENE_GROUPS,
  people_masks: true,
  parts_masks: false,
  parts_available: false,
  parts: PARTS,
  part_groups: PART_GROUPS
};

export const OFFER_CATALOG = {
  ...SCENE_CATALOG,
  runtime: 'gpu',
  models: [...SCENE_CATALOG.models, { id: 'sam3_parts', kind: 'parts', installed: false }],
  parts_available: true
};

export const PARTS_CATALOG = {
  ...SCENE_CATALOG,
  runtime: 'gpu',
  models: [...SCENE_CATALOG.models, { id: 'sam3_parts', kind: 'parts', installed: true }],
  active: { ...SCENE_CATALOG.active, parts: 'sam3_parts' },
  parts_masks: true,
  parts_available: true
};

export const SEGFORMER_CATALOG = {
  ...SCENE_CATALOG,
  models: [
    { id: 'ormbg', kind: 'subject', installed: true },
    { id: 'segformer_b0_ade', kind: 'semantic', installed: true }
  ],
  active: { subject: 'ormbg', semantic: 'segformer_b0_ade' },
  people_masks: false
};

export const PEOPLE_FACES = [
  {
    source_w: 1200,
    source_h: 800,
    x: 0.2,
    y: 0.2,
    w: 0.08,
    h: 0.12,
    face_id: 'face-hanne',
    person_id: 'person-hanne',
    label: 'Hanne Kristiansen',
    named: true,
    hidden: false
  },
  {
    source_w: 1200,
    source_h: 800,
    x: 0.5,
    y: 0.25,
    w: 0.08,
    h: 0.12,
    face_id: 'face-ola',
    person_id: 'person-ola',
    label: 'Ola Nordmann',
    named: true,
    hidden: false
  },
  {
    source_w: 1200,
    source_h: 800,
    x: 0.75,
    y: 0.3,
    w: 0.08,
    h: 0.12,
    face_id: 'face-3',
    person_id: null,
    label: 'Person 3',
    named: false,
    hidden: false
  },
  {
    source_w: 1200,
    source_h: 800,
    x: 0.6,
    y: 0.5,
    w: 0.06,
    h: 0.1,
    face_id: 'face-hidden',
    person_id: 'person-hidden',
    label: 'Hidden Hilde',
    named: true,
    hidden: true
  }
];

export const SEGFORMER_PARTS_CATALOG = {
  ...SEGFORMER_CATALOG,
  runtime: 'gpu',
  models: [...SEGFORMER_CATALOG.models, { id: 'sam3_parts', kind: 'parts', installed: true }],
  active: { ...SEGFORMER_CATALOG.active, parts: 'sam3_parts' },
  parts_masks: true,
  parts_available: true
};

export const EVERYONE = 'Everyone 3 people in this photo';

export const PERSON_3 = 'Person 3 Not named in Immich';

export const PEOPLE_LOCKED = 'People Needs EoMT Small';

export const PARTS_OFFER = 'Face and body Needs a model download';

export const PARTS_TOAST =
  'Face and body masks need SAM 3. Ask an administrator to download it in Settings.';

export type GenerateBody = { kind: string; class?: string; face_id?: string };

async function mockGenerate(page: Page, record: (body: GenerateBody) => void): Promise<void> {
  let count = 0;
  await page.route('**/api/assets/*/masks/generate', (route) => {
    record(route.request().postDataJSON() as GenerateBody);
    count += 1;
    return route.fulfill(
      json({
        raster_id: `scene-${count}`,
        prob_raster_id: `scene-prob-${count}`,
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
}

export async function mockSceneGenerate(page: Page): Promise<string[]> {
  const classes: string[] = [];
  await mockGenerate(page, (body) => classes.push(body.class ?? ''));
  return classes;
}

export async function mockPeopleGenerate(page: Page): Promise<GenerateBody[]> {
  const bodies: GenerateBody[] = [];
  await mockGenerate(page, (body) => bodies.push(body));
  return bodies;
}
