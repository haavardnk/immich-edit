import type { AssetFace } from '#lib/api/faces.ts';
import MaskPeopleRows from '#lib/components/editor/MaskPeopleRows.svelte';
import { PARTS_LOCKED } from '#lib/panels/maskToolCatalog.ts';
import ComponentHost from '#lib/testing/ComponentHost.svelte';
import { resetLayout } from '#lib/testing/layoutMock.ts';
import type { PartsGroup } from '#lib/types/masks.ts';
import { flushSync, mount, unmount, type Component, type ComponentProps } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('#lib/device/layout.svelte.ts', async () => ({
  layout: (await import('#lib/testing/layoutMock.ts')).fakeLayout
}));

type RowsProps = ComponentProps<typeof MaskPeopleRows>;

const Host: Component<{ component: Component<RowsProps>; props: RowsProps }> = ComponentHost;

const UNNAMED = 'Not named in Immich';

const OFFER = 'Face and body Needs a model download';

let target: HTMLDivElement;
let component: Record<string, unknown> | null = null;

function face(face_id: string, label: string, named: boolean, hidden = false): AssetFace {
  return {
    source_w: 100,
    source_h: 100,
    x: 0.4,
    y: 0.4,
    w: 0.2,
    h: 0.2,
    face_id,
    person_id: named ? `person-${face_id}` : null,
    label,
    named,
    hidden
  };
}

const PARTS: PartsGroup[] = [
  { id: 'face', name: 'Face', parts: [{ id: 'lips', name: 'Lips', group: 'face' }] },
  { id: 'body', name: 'Body', parts: [{ id: 'hair', name: 'Hair', group: 'body' }] }
];

function render(faces: AssetFace[], onpick = vi.fn(), extra: Partial<RowsProps> = {}): void {
  component = mount(Host, {
    target,
    props: {
      component: MaskPeopleRows,
      props: { assetId: 'asset', faces, busy: false, peopleMasks: true, onpick, ...extra }
    }
  });
  flushSync();
}

function button(text: string): HTMLButtonElement {
  const found = Array.from(document.querySelectorAll<HTMLButtonElement>('button')).find(
    (node) => node.textContent?.trim().startsWith(text) ?? false
  );
  if (!found) throw new Error(`no button ${text}`);
  return found;
}

function row(name: string): HTMLButtonElement {
  const button = target.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`);
  if (!button) throw new Error(`no row ${name}`);
  return button;
}

beforeEach(() => {
  resetLayout();
  target = document.createElement('div');
  document.body.appendChild(target);
});

afterEach(() => {
  if (component) void unmount(component);
  component = null;
  target.remove();
});

describe('MaskPeopleRows', () => {
  it('captions only the faces Immich has no name for and names rows by their text', () => {
    render([
      face('a', 'Hanne Kristiansen', true),
      face('b', 'Person 2', true),
      face('c', 'Person 3', false)
    ]);

    expect(row('Hanne Kristiansen').textContent).not.toContain(UNNAMED);
    expect(row('Person 2').textContent).not.toContain(UNNAMED);
    expect(row(`Person 3 ${UNNAMED}`).textContent).toContain(UNNAMED);
    expect(row('Everyone 3 people in this photo').textContent).toContain('3 people in this photo');
  });

  it('leaves hidden people out of the rows and the count', () => {
    render([face('a', 'Hanne Kristiansen', true), face('h', 'Hidden Hilde', true, true)]);

    expect(row('Everyone 1 person in this photo')).toBeTruthy();
    expect(target.querySelector('button[aria-label="Hidden Hilde"]')).toBeNull();
  });

  it('picks the person behind a face', () => {
    const onpick = vi.fn();
    render([face('b', 'Person 2', true)], onpick);

    row('Person 2').click();

    expect(onpick).toHaveBeenCalledWith({
      kind: 'people',
      person: { face_id: 'b', person_id: 'person-b', label: 'Person 2' }
    });
  });

  it('picks directly without parts and opens a person with them on touch', () => {
    resetLayout({ mode: 'touch' });
    const onpick = vi.fn();
    const onopen = vi.fn();
    const hanne = face('a', 'Hanne Kristiansen', true);
    render([hanne], onpick, { parts: PARTS, onopen });

    row('Hanne Kristiansen').click();
    row('Everyone 1 person in this photo').click();

    expect(onpick).not.toHaveBeenCalled();
    expect(onopen.mock.calls).toEqual([[hanne], [null]]);
    expect(row('Hanne Kristiansen').hasAttribute('data-menu-stay')).toBe(true);
    expect(row('Hanne Kristiansen').querySelector('svg')).toBeTruthy();
  });

  it('opens a parts flyout from a person row on desktop and picks a part', async () => {
    const onpick = vi.fn();
    render([face('a', 'Hanne Kristiansen', true)], onpick, { parts: PARTS });

    const hanne = row('Hanne Kristiansen');
    expect(hanne.getAttribute('aria-expanded')).toBe('false');
    hanne.click();
    await vi.waitFor(() => button('Lips'));

    expect(button('Whole person')).toBeTruthy();
    expect(document.querySelector('[role="group"][aria-labelledby]')?.textContent).toContain(
      'Face'
    );
    button('Lips').click();

    expect(onpick).toHaveBeenCalledWith({
      kind: 'parts',
      part: 'lips',
      person: { face_id: 'a', person_id: 'person-a', label: 'Hanne Kristiansen' }
    });
  });

  it('ends the list with a locked Face and body row while the download is offered', () => {
    const onpick = vi.fn();
    render([face('a', 'Hanne Kristiansen', true)], onpick, { offerParts: true });

    const offer = row(OFFER);
    expect(offer.getAttribute('aria-disabled')).toBe('true');
    expect(offer.textContent).toContain('Needs a model download');
    expect(
      target.querySelectorAll('button').item(target.querySelectorAll('button').length - 1)
    ).toBe(offer);
    offer.click();
    row('Hanne Kristiansen').click();

    expect(onpick.mock.calls).toEqual([
      [PARTS_LOCKED],
      [
        {
          kind: 'people',
          person: { face_id: 'a', person_id: 'person-a', label: 'Hanne Kristiansen' }
        }
      ]
    ]);
  });

  it('leaves the Face and body row out while nothing is offered', () => {
    render([face('a', 'Hanne Kristiansen', true)], vi.fn(), { offerParts: false });

    expect(target.querySelector(`button[aria-label="${OFFER}"]`)).toBeNull();
  });

  it('offers Face and body after Everyone in a photo without faces', () => {
    render([], vi.fn(), { offerParts: true });

    const names = Array.from(target.querySelectorAll('button')).map((button) =>
      button.getAttribute('aria-label')
    );
    expect(names).toEqual(['Everyone', OFFER]);
  });
});
