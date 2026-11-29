import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RETRY_MS, ownerNames } from './ownerNames.svelte';

const api = vi.hoisted(() => ({ getUser: vi.fn() }));

vi.mock('#lib/api/users.ts', () => api);

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
});

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
});

describe('ownerNames', () => {
  it('looks a user up once and keeps the name and colour', async () => {
    api.getUser.mockResolvedValue({ id: 'ola', name: ' Ola ', avatarColor: 'green' });

    ownerNames.ensure('ola');
    ownerNames.ensure('ola');
    await vi.waitFor(() => expect(ownerNames.get('ola')).not.toBeNull());
    ownerNames.ensure('ola');

    expect(ownerNames.get('ola')).toEqual({ name: 'Ola', color: 'green' });
    expect(api.getUser).toHaveBeenCalledTimes(1);
    expect(api.getUser).toHaveBeenCalledWith('ola');
  });

  it('falls back to the primary colour for a colour the avatar does not know', async () => {
    api.getUser.mockResolvedValue({ id: 'hanne', name: 'Hanne Kristiansen', avatarColor: 'teal' });

    ownerNames.ensure('hanne');

    await vi.waitFor(() => expect(ownerNames.get('hanne')?.color).toBe('primary'));
  });

  it('waits before asking again after a failed lookup', async () => {
    api.getUser.mockRejectedValueOnce(new Error('User not found'));

    ownerNames.ensure('gone');
    await vi.waitFor(() => expect(api.getUser).toHaveBeenCalledTimes(1));
    await Promise.resolve();
    ownerNames.ensure('gone');
    expect(api.getUser).toHaveBeenCalledTimes(1);
    expect(ownerNames.get('gone')).toBeNull();

    api.getUser.mockResolvedValue({ id: 'gone', name: 'Ola' });
    vi.setSystemTime(Date.now() + RETRY_MS);
    ownerNames.ensure('gone');

    expect(api.getUser).toHaveBeenCalledTimes(2);
    await vi.waitFor(() => expect(ownerNames.get('gone')?.name).toBe('Ola'));
  });
});
