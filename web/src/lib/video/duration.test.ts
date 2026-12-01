import { describe, expect, it } from 'vitest';
import { formatDuration } from './duration.ts';

describe('formatDuration', () => {
  it('shows minutes and padded seconds under an hour', () => {
    expect(formatDuration(42_000)).toBe('0:42');
    expect(formatDuration(62_000)).toBe('1:02');
    expect(formatDuration(599_000)).toBe('9:59');
  });

  it('adds hours with padded minutes', () => {
    expect(formatDuration(3_735_000)).toBe('1:02:15');
  });

  it('rounds to the nearest second', () => {
    expect(formatDuration(59_600)).toBe('1:00');
    expect(formatDuration(400)).toBe('0:00');
  });

  it('never goes negative', () => {
    expect(formatDuration(-5_000)).toBe('0:00');
  });
});
