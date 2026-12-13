import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  dispositionFilename,
  downloadName,
  downloadStoredExport,
  exportUrlPersisted,
  headerWarnings,
  type ExportOptions
} from './export';

const base: ExportOptions = {
  format: 'jpeg',
  quality: 90,
  metadata: 'all',
  bitDepth: '8',
  pngCompression: 'default',
  tiffCompression: 'lzw',
  lossless: false,
  colorSpace: 'srgb',
  hdr: true,
  filenameTemplate: '{name}_edit',
  resize: null,
  sharpen: null,
  watermark: null
};

describe('exportUrlPersisted', () => {
  it.each([
    ['srgb', 'color_space=srgb'],
    ['displayp3', 'color_space=displayp3']
  ] as const)('encodes %s color space', (colorSpace, expected) => {
    const url = exportUrlPersisted('a', { ...base, colorSpace });
    expect(url).toContain(expected);
  });

  it('encodes whether to include hdr', () => {
    expect(exportUrlPersisted('a', base)).toContain('hdr=true');
    expect(exportUrlPersisted('a', { ...base, hdr: false })).toContain('hdr=false');
  });

  it('encodes the filename template', () => {
    expect(exportUrlPersisted('a', base)).toContain('filename_template=%7Bname%7D_edit');
  });

  it('encodes a resize only when one is set', () => {
    expect(exportUrlPersisted('a', base)).not.toContain('resize_mode');
    const boxed = exportUrlPersisted('a', {
      ...base,
      resize: { mode: 'dimensions', width: 1600, height: null, enlarge: true }
    });
    expect(boxed).toContain('resize_mode=dimensions&resize_width=1600&resize_enlarge=true');
    expect(boxed).not.toContain('resize_height');
    const scaled = exportUrlPersisted('a', { ...base, resize: { mode: 'percent', percent: 25 } });
    expect(scaled).toContain('resize_mode=percent&resize_percent=25');
    const sized = exportUrlPersisted('a', {
      ...base,
      resize: { mode: 'megapixels', megapixels: 12, enlarge: false }
    });
    expect(sized).toContain('resize_mode=megapixels&resize_megapixels=12&resize_enlarge=false');
  });

  it.each([
    [null, ''],
    [
      { media: 'screen', amount: 'low', ppi: 300 },
      'output_sharpen_media=screen&output_sharpen_amount=low'
    ],
    [
      { media: 'matte', amount: 'standard', ppi: 240 },
      'output_sharpen_media=matte&output_sharpen_amount=standard&output_sharpen_ppi=240'
    ]
  ] as const)('encodes output sharpening %o', (sharpen, expected) => {
    const url = exportUrlPersisted('a', { ...base, sharpen });
    if (!sharpen) expect(url).not.toContain('output_sharpen');
    else expect(url.endsWith(expected)).toBe(true);
  });

  it('encodes a watermark as fractions only when one is set', () => {
    expect(exportUrlPersisted('a', base)).not.toContain('watermark');
    const url = exportUrlPersisted('a', {
      ...base,
      watermark: { id: 'wm', size: 25, opacity: 60, anchor: 'top_left', inset: 5 }
    });
    expect(url).toContain(
      'watermark_id=wm&watermark_size=0.25&watermark_opacity=0.6&watermark_anchor=top_left&watermark_inset=0.05'
    );
  });
});

describe('dispositionFilename', () => {
  it.each([
    [
      `attachment; filename="Fjord ___.jpg"; filename*=UTF-8''Fjord%20%C3%A6%C3%B8%C3%A5.jpg`,
      'Fjord æøå.jpg'
    ],
    ['attachment; filename="IMG_0001_edit.jpg"', 'IMG_0001_edit.jpg'],
    [`attachment; filename*=UTF-8''%E0%A4%A`, null],
    ['attachment', null],
    [null, null]
  ])('reads %s', (header, name) => {
    expect(dispositionFilename(header)).toBe(name);
  });
});

describe('headerWarnings', () => {
  it.each([
    ['["Metadata not copied: fj\\u00f8rd"]', ['Metadata not copied: fjørd']],
    ['["a",2]', ['a']],
    ['{"a":1}', []],
    ['not json', []],
    [null, []]
  ])('reads %s', (header, warnings) => {
    expect(headerWarnings(header)).toEqual(warnings);
  });
});

describe('downloadStoredExport', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('renders the stored edits with the given options', async () => {
    const fetchMock = vi.fn(
      async (_input: RequestInfo | URL) =>
        new Response('jpg', {
          headers: {
            'content-disposition': 'attachment; filename="IMG_1_edit.jpg"',
            'x-export-warnings': '["Metadata not copied"]'
          }
        })
    );
    vi.stubGlobal('fetch', fetchMock);

    const download = await downloadStoredExport('a', base);
    expect(fetchMock.mock.calls[0]?.[0]).toBe(exportUrlPersisted('a', base));
    expect(download.filename).toBe('IMG_1_edit.jpg');
    expect(download.warnings).toEqual(['Metadata not copied']);
    expect(downloadName('a', download, 'jpeg')).toBe('IMG_1_edit.jpg');
    expect(downloadName('a', { ...download, filename: null }, 'tiff')).toBe('a.tif');
  });
});
