import { getUser } from '#lib/api/users.ts';
import { FailureBackoff } from '#lib/utils/failureBackoff.ts';

export const RETRY_MS = 30_000;

const AVATAR_COLORS = [
  'primary',
  'pink',
  'red',
  'yellow',
  'blue',
  'green',
  'purple',
  'orange',
  'gray',
  'amber'
] as const;

export type AvatarColor = (typeof AVATAR_COLORS)[number];

export type OwnerName = { name: string; color: AvatarColor };

function avatarColor(value: string | undefined): AvatarColor {
  return AVATAR_COLORS.find((color) => color === value) ?? 'primary';
}

class OwnerNamesStore {
  #names = $state.raw<Record<string, OwnerName>>({});
  #pending = new Set<string>();
  #failed = new FailureBackoff(RETRY_MS);

  get(id: string): OwnerName | null {
    return this.#names[id] ?? null;
  }

  ensure(id: string): void {
    if (this.#names[id] || this.#pending.has(id) || this.#failed.waiting(id)) return;
    this.#pending.add(id);
    void getUser(id)
      .then(
        (user) => {
          const owner = { name: user.name.trim(), color: avatarColor(user.avatarColor) };
          this.#names = { ...this.#names, [id]: owner };
        },
        () => this.#failed.fail([id])
      )
      .finally(() => this.#pending.delete(id));
  }
}

export const ownerNames = new OwnerNamesStore();
