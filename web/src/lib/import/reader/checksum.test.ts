import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { checksum } from './checksum.ts';

describe('checksum', () => {
  it.each([0, 1000, 9_000_000])('takes the SHA-1 of %i bytes', async (length) => {
    const bytes = Uint8Array.from({ length }, (_, i) => i % 251);
    const want = createHash('sha1').update(bytes).digest('hex');
    expect(await checksum(new Blob([bytes]))).toBe(want);
  });
});
