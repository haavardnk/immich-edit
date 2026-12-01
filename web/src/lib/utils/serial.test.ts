import { serial } from '#lib/utils/serial.ts';
import { describe, expect, it } from 'vitest';

describe('serial', () => {
  it('runs each task after the previous one settles', async () => {
    const inOrder = serial();
    const log: string[] = [];
    let release = (): void => {};
    const first = inOrder(async () => {
      log.push('first start');
      await new Promise<void>((done) => (release = done));
      log.push('first end');
      return 1;
    });
    const second = inOrder(async () => {
      log.push('second start');
      return 2;
    });
    await Promise.resolve();
    expect(log).toEqual(['first start']);
    release();
    await expect(first).resolves.toBe(1);
    await expect(second).resolves.toBe(2);
    expect(log).toEqual(['first start', 'first end', 'second start']);
  });

  it('resumes each caller before the next task starts', async () => {
    const inOrder = serial();
    const log: string[] = [];
    const a = inOrder(async () => 'a').then((value) => log.push(value));
    const b = inOrder(async () => {
      log.push('b task');
      return 'b';
    }).then((value) => log.push(value));
    await Promise.all([a, b]);
    expect(log).toEqual(['a', 'b task', 'b']);
  });

  it('keeps running after a task fails', async () => {
    const inOrder = serial();
    const failed = inOrder(() => Promise.reject(new Error('boom')));
    await expect(failed).rejects.toThrow('boom');
    await expect(inOrder(async () => 'next')).resolves.toBe('next');
  });
});
