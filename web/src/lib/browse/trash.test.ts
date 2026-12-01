import { beforeEach, describe, expect, it } from 'vitest';
import { session } from '#lib/stores/session.svelte.ts';
import { reasonFor } from '#lib/browse/capabilities.ts';
import { TRASH_OFF, planTrash, trashBlocked, trashDialogText, trashedMessage } from './trash';

const A = '11111111-1111-1111-1111-111111111111';
const B = '22222222-2222-2222-2222-222222222222';
const C = '33333333-3333-3333-3333-333333333333';
const LIBRARY = '44444444-4444-4444-8444-444444444444';

beforeEach(() => {
  session.set({ id: 'me', email: 'me@x', name: 'Me', is_admin: false, auth_kind: 'password' });
});

describe('planTrash', () => {
  it('splits owned masters, copies and shared photos', () => {
    const plan = planTrash(
      [{ id: A, ownerId: 'me' }, { id: `${B}_1` }, { id: C, ownerId: 'partner' }],
      [{ id: A }, { id: `${A}_1`, copyOf: A }, { id: `${B}_1`, copyOf: B }]
    );
    expect(plan).toEqual({
      masters: [A],
      copies: [`${B}_1`],
      versions: [`${A}_1`],
      skipped: 1,
      external: 0,
      noun: 'photo'
    });
  });

  it('counts owned photos from an external library once', () => {
    const external = { id: A, ownerId: 'me', libraryId: LIBRARY };
    const plan = planTrash(
      [
        external,
        external,
        { id: B, ownerId: 'me' },
        { id: C, ownerId: 'partner', libraryId: LIBRARY }
      ],
      []
    );
    expect(plan.external).toBe(1);
  });

  it('names videos and mixed picks', () => {
    const videos = planTrash(
      [
        { id: A, ownerId: 'me', type: 'VIDEO' },
        { id: B, ownerId: 'me', type: 'VIDEO' }
      ],
      []
    );
    expect(videos.noun).toBe('video');
    expect(trashDialogText(videos, 30).lines[0]).toMatch(/^2 videos move to the Immich trash/);
    const mixed = planTrash(
      [
        { id: A, ownerId: 'me', type: 'VIDEO' },
        { id: B, ownerId: 'me', type: 'IMAGE' }
      ],
      []
    );
    expect(mixed.noun).toBe('item');
  });

  it('lets a picked copy travel with its trashed master', () => {
    const plan = planTrash(
      [{ id: A, ownerId: 'me' }, { id: `${A}_2` }],
      [{ id: A }, { id: `${A}_2`, copyOf: A }]
    );
    expect(plan.copies).toEqual([]);
    expect(plan.versions).toEqual([`${A}_2`]);
  });
});

describe('trashBlocked', () => {
  it('refuses shared photos and a disabled trash', () => {
    const shared = planTrash([{ id: C, ownerId: 'partner' }], []);
    expect(trashBlocked(shared, true)).toBe(reasonFor('trash'));
    const owned = planTrash([{ id: A, ownerId: 'me' }], []);
    expect(trashBlocked(owned, false)).toBe(TRASH_OFF);
    expect(trashBlocked(owned, true)).toBeNull();
  });

  it('lets copies go while the Immich trash is off', () => {
    expect(trashBlocked(planTrash([{ id: `${A}_1` }], []), false)).toBeNull();
  });
});

describe('trashDialogText', () => {
  it('names the trash period and what goes with the photos', () => {
    const plan = {
      masters: [A, B],
      copies: [`${C}_1`],
      versions: [`${A}_1`],
      skipped: 1,
      external: 0,
      noun: 'photo' as const
    };
    const text = trashDialogText(plan, 30);
    expect(text.title).toBe('Move to Immich trash');
    expect(text.lines).toEqual([
      '2 photos move to the Immich trash. Immich deletes them for good after 30 days; restore them from the Immich trash until then.',
      '1 virtual copy goes with them and comes back on restore.',
      '1 virtual copy is deleted from immich-edit. This cannot be undone.',
      '1 photo shared by another Immich user is skipped.'
    ]);
  });

  it('asks to delete when only copies are picked', () => {
    const text = trashDialogText(
      {
        masters: [],
        copies: [`${A}_1`],
        versions: [],
        skipped: 0,
        external: 0,
        noun: 'photo' as const
      },
      30
    );
    expect(text).toMatchObject({ title: 'Delete virtual copy', confirm: 'Delete' });
  });

  it('warns that a read-only external library brings photos back', () => {
    const text = trashDialogText(
      { masters: [A], copies: [], versions: [], skipped: 0, external: 1, noun: 'photo' as const },
      30
    );
    expect(text.lines[1]).toBe(
      'This photo is from an external library. Immich can only delete its file with write access to the library folder; without it, the next library scan imports it again.'
    );
  });
});

describe('helpers', () => {
  it('summarises what happened', () => {
    expect(trashedMessage(2, 0)).toBe('Moved 2 photos to the Immich trash');
    expect(trashedMessage(1, 2)).toBe(
      'Moved 1 photo to the Immich trash and deleted 2 virtual copies'
    );
    expect(trashedMessage(0, 1)).toBe('Deleted 1 virtual copy');
    expect(trashedMessage(1, 0, 'video')).toBe('Moved 1 video to the Immich trash');
  });
});
