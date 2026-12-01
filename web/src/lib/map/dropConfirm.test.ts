import { DropConfirm, dropQuestion, placeLine } from '#lib/map/dropConfirm.svelte.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('#lib/api/map.ts', () => ({
  reverseGeocode: vi.fn(() => Promise.resolve({ city: 'Bergen', state: null, country: 'Norway' }))
}));

const DROP = { ids: ['a', 'b'], lat: 60, lon: 5, verb: 'move' as const, pin: false };

const HYTTA = {
  id: 'hytta',
  name: 'Hytta',
  radius_m: 100,
  lat: 60.6289,
  lon: 6.4153,
  city: 'Voss',
  state: 'Vestland',
  country: null,
  created_at: '',
  used_at: ''
};

describe('drop confirmation', () => {
  afterEach(() => browsing.clear());

  it('words the question for one photo or many', () => {
    browsing.set([asset('a'), asset('b')]);
    expect(dropQuestion({ ids: ['a'], verb: 'place', saved: null })).toBe('Place this photo here?');
    expect(dropQuestion({ ...DROP, saved: null })).toBe('Move 2 photos here?');
    expect(dropQuestion({ ...DROP, saved: HYTTA })).toBe('Move 2 photos at Hytta?');
    expect(placeLine({ city: 'Bergen', state: null, country: 'Norway' })).toBe('Bergen, Norway');
    expect(placeLine(null)).toBeNull();
  });

  it('names videos and mixed drops by what is listed', () => {
    browsing.set([asset('a'), asset('b', { type: 'VIDEO' })]);
    expect(dropQuestion({ ids: ['b'], verb: 'place', saved: null })).toBe('Place this video here?');
    expect(dropQuestion({ ...DROP, saved: null })).toBe('Move 2 items here?');
  });

  it('calls markers it has not loaded items', () => {
    browsing.set([asset('a')]);
    expect(dropQuestion({ ids: ['gone'], verb: 'place', saved: null })).toBe(
      'Place this item here?'
    );
    expect(dropQuestion({ ...DROP, saved: null })).toBe('Move 2 items here?');
  });

  it('resolves with the named place on confirm and false on cancel', async () => {
    const confirm = new DropConfirm();
    const first = confirm.ask(DROP);
    await vi.waitFor(() => expect(confirm.pending?.named).toBe(true));
    confirm.confirm();
    await expect(first).resolves.toEqual({ city: 'Bergen', state: null, country: 'Norway' });
    const second = confirm.ask(DROP);
    confirm.cancel();
    await expect(second).resolves.toBe(false);
    expect(confirm.pending).toBeNull();
  });

  it('names a saved place at once instead of asking Immich', async () => {
    const confirm = new DropConfirm();
    const asked = confirm.ask({ ...DROP, saved: HYTTA });
    expect(confirm.pending).toMatchObject({
      named: true,
      place: { city: 'Voss', state: 'Vestland', country: null }
    });
    confirm.confirm();
    await expect(asked).resolves.toEqual({ city: 'Voss', state: 'Vestland', country: null });
  });

  it('cancels an earlier drop when a new one starts', async () => {
    const confirm = new DropConfirm();
    const first = confirm.ask(DROP);
    void confirm.ask(DROP);
    await expect(first).resolves.toBe(false);
  });
});
