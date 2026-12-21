import { afterEach, describe, it, expect } from 'vitest';
import { immichCapabilities } from '#lib/stores/immichCapabilities.svelte.ts';
import { looksLikeFilename, resolveSearchMode } from './searchMode';

describe('looksLikeFilename', () => {
  it.each([
    'DSC00195',
    'IMG_1234',
    '_DSC1234',
    'P1000123',
    'file.arw',
    'photo.jpg',
    'scan.tiff',
    '12345',
    'PXL_20240101_123456789',
    'IMG_20240101_123456',
    '20240101_123456',
    'IMG_0001_edit',
    'DSC_0042-2',
    'IMG_1234.MOV',
    'clip.mp4',
    'photo.webp',
    'shot.avif',
    'IMGP1234.PEF',
    'MVIMG_20240101_123456',
    'IMG_E1234',
    'PXL_20240101_123456789.MP',
    'IMG_1234-Edit-2',
    'DSC00195-Enhanced-NR',
    '2024-01-01'
  ])('treats %s as a filename', (q) => {
    expect(looksLikeFilename(q)).toBe(true);
  });

  it.each([
    'red car',
    'sunset',
    'beach at night',
    'dog',
    'sunset_2',
    'mt.fuji',
    'F-150',
    'T-800',
    '100-dogs',
    '2023-vacation',
    '',
    '   '
  ])('treats %s as description', (q) => {
    expect(looksLikeFilename(q)).toBe(false);
  });
});

describe('resolveSearchMode', () => {
  afterEach(() => {
    immichCapabilities.smartSearch = true;
    immichCapabilities.ocr = true;
  });

  it.each([
    ['red car', 'filename', 'filename'],
    ['DSC00195', 'context', 'context'],
    ['red car', 'description', 'description'],
    ['/photos/2024', 'path', 'path'],
    ['open', 'ocr', 'ocr'],
    ['DSC00195', 'bogus', 'filename'],
    ['red car', null, 'context']
  ])('resolves %s with mode %s to %s', (query, explicit, expected) => {
    expect(resolveSearchMode(query, explicit)).toBe(expected);
  });

  it('falls back from modes the Immich server lacks', () => {
    immichCapabilities.smartSearch = false;
    immichCapabilities.ocr = false;
    expect(resolveSearchMode('red car', 'context')).toBe('filename');
    expect(resolveSearchMode('red car', 'ocr')).toBe('filename');
    expect(resolveSearchMode('red car', null)).toBe('filename');
  });
});
