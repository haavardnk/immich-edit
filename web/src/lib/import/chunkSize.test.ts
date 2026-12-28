import { ChunkSize } from '#lib/import/chunkSize.ts';
import { expect, it } from 'vitest';

const MIB = 1024 * 1024;

it('grows on a fast connection up to 16 MiB', () => {
  const size = new ChunkSize();
  for (let sent = 0; sent < 5; sent += 1) size.sent(size.bytes, 100);
  expect(size.bytes).toBe(16 * MIB);
});

it('does not grow on a short last chunk', () => {
  const size = new ChunkSize();
  size.sent(10, 1);
  expect(size.bytes).toBe(4 * MIB);
});

it('shrinks on a slow connection, but not below 1 MiB', () => {
  const size = new ChunkSize();
  for (let sent = 0; sent < 5; sent += 1) size.sent(size.bytes, 60_000);
  expect(size.bytes).toBe(MIB);
});

it('stays under a size that was refused', () => {
  const size = new ChunkSize();
  expect(size.refused()).toBe(true);
  size.sent(size.bytes, 100);
  expect(size.bytes).toBe(2 * MIB);
  expect(size.refused()).toBe(true);
  expect(size.refused()).toBe(false);
});
