import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ControlsIdle } from './controlsIdle.svelte';

describe('ControlsIdle', () => {
  let delay = 2_000;
  let controls: ControlsIdle;

  beforeEach(() => {
    vi.useFakeTimers();
    delay = 2_000;
    controls = new ControlsIdle(() => delay);
  });

  afterEach(() => {
    controls.dispose();
    vi.useRealTimers();
  });

  it('goes idle once the delay passes after a wake', () => {
    controls.wake();
    vi.advanceTimersByTime(1_999);
    expect(controls.idle).toBe(false);
    vi.advanceTimersByTime(1);
    expect(controls.idle).toBe(true);
  });

  it('restarts the countdown on every wake and reads the delay each time', () => {
    controls.wake();
    vi.advanceTimersByTime(1_500);
    delay = 3_000;
    controls.wake();
    vi.advanceTimersByTime(2_999);
    expect(controls.idle).toBe(false);
    vi.advanceTimersByTime(1);
    expect(controls.idle).toBe(true);
  });

  it('holds the controls awake until woken again', () => {
    controls.wake();
    controls.hold();
    vi.advanceTimersByTime(10_000);
    expect(controls.idle).toBe(false);
  });

  it('sleeps at once and cancels a pending countdown', () => {
    controls.wake();
    controls.sleep();
    expect(controls.idle).toBe(true);
    controls.toggle();
    expect(controls.idle).toBe(false);
    controls.toggle();
    expect(controls.idle).toBe(true);
    vi.advanceTimersByTime(10_000);
    expect(controls.idle).toBe(true);
  });

  it('stays awake while pinned and resumes the countdown once the last pin lifts', () => {
    controls.pin('focus');
    controls.pin('hover');
    controls.wake();
    controls.sleep();
    vi.advanceTimersByTime(10_000);
    expect(controls.idle).toBe(false);

    controls.unpin('hover', true);
    vi.advanceTimersByTime(10_000);
    expect(controls.idle).toBe(false);
    controls.unpin('focus', true);
    vi.advanceTimersByTime(delay);
    expect(controls.idle).toBe(true);
  });

  it('lifts a pin without a countdown while paused, and ignores a pin it never had', () => {
    controls.pin('focus');
    controls.unpin('focus', false);
    controls.unpin('hover', true);
    vi.advanceTimersByTime(10_000);
    expect(controls.idle).toBe(false);
    controls.sleep();
    expect(controls.idle).toBe(true);
  });

  it('never goes idle after it is disposed', () => {
    controls.wake();
    controls.dispose();
    vi.advanceTimersByTime(10_000);
    expect(controls.idle).toBe(false);
  });
});
