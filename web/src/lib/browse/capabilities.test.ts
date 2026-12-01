import { beforeEach, describe, expect, it } from 'vitest';
import { session } from '#lib/stores/session.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import {
  allows,
  blockedFor,
  blockers,
  causedBy,
  causeOf,
  deselectLabel,
  offendersOf,
  reasonFor
} from './capabilities';

const COPY = '6f1a2b3c-4d5e-4f60-8a71-b2c3d4e5f607_1';
const MINE = asset('mine', { ownerId: 'me' });
const LEGACY = asset('legacy');
const SHARED = asset('shared', { ownerId: 'partner' });
const SHARED_COPY = asset(COPY, { ownerId: 'partner' });

beforeEach(() => {
  session.set({ id: 'me', email: 'me@x', name: 'Me', is_admin: false, auth_kind: 'password' });
});

describe('blockers', () => {
  it('blocks nothing on a photo the user owns or that names no owner', () => {
    expect(blockers(MINE)).toEqual([]);
    expect(blockers(LEGACY)).toEqual([]);
  });

  it('blocks metadata, trash and stack on a photo shared by another user', () => {
    expect(blockers(SHARED)).toEqual([
      { capability: 'metadata', cause: 'shared' },
      { capability: 'trash', cause: 'shared' },
      { capability: 'stack', cause: 'shared' }
    ]);
  });

  it('lets a virtual copy of a shared photo go to the trash only', () => {
    expect(allows(SHARED_COPY, 'trash')).toBe(true);
    expect(allows(SHARED_COPY, 'metadata')).toBe(false);
    expect(allows(SHARED_COPY, 'stack')).toBe(false);
  });
});

describe('blockedFor', () => {
  it('blocks metadata when any photo is blocked', () => {
    expect(blockedFor([MINE, SHARED], 'metadata')).toBe(true);
    expect(blockedFor([MINE, LEGACY], 'metadata')).toBe(false);
    expect(blockedFor([], 'metadata')).toBe(false);
  });

  it('blocks trash and stack only when every photo is blocked', () => {
    expect(blockedFor([MINE, SHARED], 'trash')).toBe(false);
    expect(blockedFor([SHARED], 'trash')).toBe(true);
    expect(blockedFor([SHARED_COPY], 'trash')).toBe(false);
    expect(blockedFor([], 'trash')).toBe(true);
    expect(blockedFor([SHARED], 'stack')).toBe(true);
  });

  it('counts unloaded photos as allowed for a gate that skips the blocked ones', () => {
    expect(blockedFor([SHARED], 'stack', 2)).toBe(false);
    expect(blockedFor([SHARED], 'metadata', 2)).toBe(true);
  });
});

describe('offenders', () => {
  it('lists the blocked photos per capability and per cause', () => {
    const picked = [MINE, SHARED, SHARED_COPY];
    expect(offendersOf(picked, 'metadata')).toEqual([SHARED, SHARED_COPY]);
    expect(offendersOf(picked, 'trash')).toEqual([SHARED]);
    expect(causedBy(picked, 'shared')).toEqual([SHARED, SHARED_COPY]);
    expect(causeOf('metadata')).toBe('shared');
  });
});

describe('reasons', () => {
  it('keeps the owner wording for one and for several photos', () => {
    expect(reasonFor('metadata')).toBe(
      'Shared by another Immich user. Only the owner can rate, flag, label or tag it.'
    );
    expect(reasonFor('metadata', false)).toBe(
      'Some selected photos are shared by another Immich user. Only the owner can rate, flag, label or tag them.'
    );
    expect(reasonFor('trash', false)).toBe(
      'Shared by another Immich user. Only the owner can move a photo to the trash.'
    );
    expect(reasonFor('stack')).toBe('Shared by another Immich user. Only the owner can stack it.');
    expect(reasonFor('stack', false)).toBe(
      'The selected photos are shared by another Immich user. Only the owner can stack them.'
    );
    expect(deselectLabel('shared')).toBe('Deselect shared');
  });
});
