import type { TileFacts } from '#lib/browse/tileContent.ts';
import {
  DEFAULT_TILE_OVERLAY,
  withIcon,
  type TileInfo,
  type TileOverlay
} from '#lib/browse/tileOverlay.ts';
import { album } from '#lib/testing/albums.ts';
import { session } from '#lib/stores/session.svelte.ts';
import { asset, exif } from '#lib/testing/assets.ts';
import ComponentHost from '#lib/testing/ComponentHost.svelte';
import { northOf, savedPlace } from '#lib/testing/places.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import type { ExifInfo } from '#lib/types/asset.ts';
import { captureTime, fmtDay } from '#lib/utils/exif.ts';
import { flushSync, mount, unmount, type Component, type ComponentProps } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import AssetTile from './AssetTile.svelte';

const users = vi.hoisted(() => ({ getUser: vi.fn() }));

vi.mock('$app/state', () => ({ page: { url: new URL('http://localhost/photos'), params: {} } }));
vi.mock('#lib/api/users.ts', () => users);

type TileProps = ComponentProps<typeof AssetTile>;

const Host: Component<{ component: Component<TileProps>; props: TileProps }> = ComponentHost;

const NO_FACTS: TileFacts = {
  edited: false,
  hdr: false,
  albums: null,
  tags: null,
  places: []
};

const RATED = asset('a', {
  originalFileName: 'DSCF4120.RAF',
  fileCreatedAt: '2026-10-31T09:00:00.000Z',
  exifInfo: { rating: 3 } as ExifInfo
});

let target: HTMLDivElement;
let component: Record<string, unknown> | null = null;

function render(
  info: TileInfo,
  options: {
    item?: AssetSummary;
    overlay?: TileOverlay;
    facts?: TileFacts;
    width?: number;
    height?: number;
    rate?: boolean;
    selected?: boolean;
  } = {}
): void {
  if (component) void unmount(component);
  component = mount(Host, {
    target,
    props: {
      component: AssetTile,
      props: {
        asset: options.item ?? RATED,
        info,
        overlay: options.overlay ?? DEFAULT_TILE_OVERLAY,
        facts: options.facts ?? NO_FACTS,
        width: options.width ?? 220,
        height: options.height ?? 150,
        onRate: options.rate ? () => {} : undefined,
        selected: options.selected ?? false
      }
    }
  });
  flushSync();
}

function band(): HTMLElement | null {
  return target.querySelector<HTMLElement>('[data-testid="tile-info"]');
}

function cluster(): HTMLElement | null {
  return target.querySelector<HTMLElement>('[data-testid="tile-cluster"]');
}

function named(name: string): HTMLElement | null {
  return target.querySelector<HTMLElement>(`[aria-label="${name}"]`);
}

beforeEach(() => {
  target = document.createElement('div');
  document.body.appendChild(target);
});

afterEach(() => {
  if (component) void unmount(component);
  component = null;
  target.remove();
});

describe('AssetTile overlay', () => {
  it('pins the icon cluster in icons mode and reveals the name on hover', () => {
    render('icons');

    expect(band()?.className).toContain('opacity-100');
    expect(cluster()?.querySelector('[aria-label="3 stars"]')).not.toBeNull();
    const name = target.querySelector('[data-testid="tile-name"]');
    expect(name?.textContent).toBe('DSCF4120.RAF');
    expect(name?.className).toContain('hidden group-hover:block');
  });

  it('keeps an empty icons band hover-only', () => {
    render('icons', { item: asset('b') });

    expect(band()?.className).toContain('opacity-0 group-hover:opacity-100');
    expect(cluster()).toBeNull();
  });

  it('shows as many detail lines as the height fits in full mode', () => {
    render('full', { height: 150 });

    const lines = [...(band()?.querySelectorAll('.truncate') ?? [])].map(
      (line) => line.textContent
    );
    expect(lines).toEqual(['DSCF4120.RAF', fmtDay(captureTime(RATED))]);
    expect(band()?.className).toContain('opacity-100');
  });

  it('drops every detail line on low tiles', () => {
    render('full', { height: 72, width: 100 });

    expect(target.querySelector('[data-testid="tile-name"]')).toBeNull();
    expect(band()?.className).toContain('pb-1');
  });

  it('pins the stars in full mode and takes the rating out of the cluster', () => {
    render('full', { height: 150, rate: true });

    const stars = target.querySelector('[role="radiogroup"]')?.closest('span.pointer-events-auto');
    expect(stars?.className).toMatch(/(^|\s)flex(\s|$)/);
    expect(cluster()?.querySelector('[aria-label="3 stars"]') ?? null).toBeNull();
  });

  it('swaps the rating badge for hover stars outside full mode', () => {
    render('icons', { rate: true });

    expect(cluster()?.querySelector('[aria-label="3 stars"]')?.className).toContain(
      'group-hover:hidden'
    );
  });

  it('keeps the top marks hover-only in hover only mode', () => {
    render('none', { facts: { ...NO_FACTS, edited: true } });

    expect(named('Edited')?.className).toContain('opacity-0');
    render('icons', { facts: { ...NO_FACTS, edited: true } });
    expect(named('Edited')?.className).not.toContain('opacity-0');
  });

  it('counts albums only when the tile has room', () => {
    const overlay = withIcon(DEFAULT_TILE_OVERLAY, 'albums', true);
    const facts = { ...NO_FACTS, albums: [album('x'), album('y')] };
    render('icons', { overlay, facts });

    expect(named('2 albums')?.textContent?.trim()).toBe('2');
    render('icons', { overlay, facts, width: 80, height: 72 });
    expect(named('2 albums')?.textContent?.trim()).toBe('');
  });

  it('stacks the last line over the cluster on narrow tiles', () => {
    render('full', { width: 100, height: 150 });

    expect(cluster()?.parentElement?.className).toContain('flex-col');
    expect(cluster()?.previousElementSibling?.className).not.toContain('max-w-[62%]');
  });

  it('gives the last line the whole row when no icon shares it', () => {
    render('full', { item: { ...RATED, exifInfo: null }, width: 200, height: 150 });

    expect(cluster()).toBeNull();
    const lines = band()?.querySelectorAll('.truncate') ?? [];
    expect(lines[lines.length - 1]?.className).not.toContain('max-w-[62%]');
  });

  it('keeps the last line whole up to 62% and lets the cluster drop icons', () => {
    render('full', { width: 200, height: 150 });

    expect(cluster()?.previousElementSibling?.className).toContain('max-w-[62%] shrink-0');
    expect(cluster()?.className).not.toContain('max-w-[62%]');
  });

  it('truncates a saved place name but keeps its distance whole', () => {
    const hytta = { lat: 60.6289, lon: 6.4153 };
    const near = northOf(hytta, 40);
    const item = asset('h', {
      exifInfo: exif({ city: 'Voss', latitude: near.lat, longitude: near.lon })
    });
    const places = [savedPlace('hytta', hytta, 100, 'Hytta')];
    const overlay: TileOverlay = { icons: [], details: ['place'] };
    render('full', { item, overlay, facts: { ...NO_FACTS, places } });

    const name = target.querySelector<HTMLElement>('[data-testid="tile-name"]');
    expect(name?.textContent?.replace(/\s+/g, ' ').trim()).toBe('Hytta · 40 m');
    const parts = name?.querySelectorAll(':scope > span > span') ?? [];
    expect(parts[0]?.className).toContain('truncate');
    expect(parts[1]?.className).toContain('shrink-0');
    expect(parts[1]?.textContent).toBe(' · 40 m');
  });
});

describe('AssetTile owner', () => {
  const OLA_ID = 'user-ola';
  const SHARED = asset('s', { ownerId: OLA_ID });

  beforeEach(() => {
    session.set({ id: 'me', email: 'me@x', name: 'Me', is_admin: false, auth_kind: 'password' });
    users.getUser.mockResolvedValue({ id: OLA_ID, name: 'Ola', avatarColor: 'green' });
  });

  afterEach(() => {
    vi.clearAllMocks();
  });

  it('shows the owner on a selected photo shared by someone else', async () => {
    render('none', { item: SHARED, selected: true });

    await vi.waitFor(() => expect(named('Shared by Ola')).not.toBeNull());
    expect(named('Shared by Ola')?.textContent?.trim()).toBe('O');
    expect(named('Shared by Ola')?.className).not.toContain('opacity-0');
    expect(users.getUser).toHaveBeenCalledWith(OLA_ID);
  });

  it('leaves unselected shared photos and selected own photos unmarked', () => {
    render('icons', { item: SHARED });
    expect(target.querySelector('[aria-label^="Shared by"]')).toBeNull();

    render('icons', { item: asset('mine', { ownerId: 'me' }), selected: true });
    expect(target.querySelector('[aria-label^="Shared by"]')).toBeNull();
    expect(users.getUser).not.toHaveBeenCalled();
  });

  it('shows a person glyph when the owner cannot be looked up', async () => {
    users.getUser.mockRejectedValue(new Error('User not found'));

    render('icons', { item: asset('t', { ownerId: 'user-gone' }), selected: true });

    await vi.waitFor(() => expect(users.getUser).toHaveBeenCalledWith('user-gone'));
    await new Promise((resolve) => setTimeout(resolve));
    expect(named('Shared by another Immich user')).not.toBeNull();

    render('icons', { item: asset('t', { ownerId: 'user-gone' }), selected: true });
    await new Promise((resolve) => setTimeout(resolve));
    expect(named('Shared by another Immich user')).not.toBeNull();
    expect(users.getUser).toHaveBeenCalledTimes(1);
  });
});
