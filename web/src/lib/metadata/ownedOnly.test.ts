import { beforeEach, describe, expect, it, vi } from 'vitest';
import { session } from '#lib/stores/session.svelte.ts';
import { asset } from '#lib/testing/assets.ts';

const push = vi.hoisted(() => vi.fn());
vi.mock('#lib/stores/toasts.svelte.ts', () => ({ toasts: { push } }));

const { ownedOnly } = await import('./ownedOnly');

const MINE = asset('mine', { ownerId: 'me' });
const THEIRS = asset('theirs', { ownerId: 'partner' });
const THEIR_CLIP = asset('their-clip', { ownerId: 'partner', type: 'VIDEO' });

beforeEach(() => {
  push.mockReset();
  session.set({ id: 'me', email: 'me@x', name: 'Me', is_admin: false, auth_kind: 'password' });
});

describe('ownedOnly', () => {
  it('keeps every owned asset quietly', () => {
    expect(ownedOnly([MINE])).toEqual([MINE]);
    expect(push).not.toHaveBeenCalled();
  });

  it('refuses when another user owns them all', () => {
    expect(ownedOnly([THEIR_CLIP])).toBeNull();
    expect(push).toHaveBeenCalledWith('warn', 'Another Immich user owns these videos');
  });

  it('leaves out the shared ones and names them', () => {
    expect(ownedOnly([MINE, THEIRS, THEIR_CLIP])).toEqual([MINE]);
    expect(push).toHaveBeenCalledWith('info', '2 items owned by someone else left out');
  });
});
