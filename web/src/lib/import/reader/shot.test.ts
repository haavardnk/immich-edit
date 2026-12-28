import { exifTime } from '#lib/import/reader/shot.ts';
import { expect, it } from 'vitest';

it('reads the camera clock and refuses days that do not exist', () => {
  expect(exifTime('2026:12:22 10:08:00')).toBe('2026-12-22T10:08:00');
  for (const broken of ['0000:00:00 00:00:00', '2026:00:00 00:00:00', '2026:02:31 10:00:00', '']) {
    expect(exifTime(broken), broken).toBeNull();
  }
});
