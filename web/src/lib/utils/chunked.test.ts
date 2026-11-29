import { describe, expect, it } from 'vitest';
import { chunked } from './chunked';

describe('chunked', () => {
  it('splits a list into runs of at most the given size', () => {
    expect(chunked([1, 2, 3], 2)).toEqual([[1, 2], [3]]);
    expect(chunked([], 2)).toEqual([]);
  });
});
