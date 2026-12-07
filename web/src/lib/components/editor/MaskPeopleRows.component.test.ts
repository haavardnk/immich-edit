import type { AssetFace } from '#lib/api/faces.ts';
import ComponentHost from '#lib/testing/ComponentHost.svelte';
import { flushSync, mount, unmount, type Component, type ComponentProps } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import MaskPeopleRows from './MaskPeopleRows.svelte';

type RowsProps = ComponentProps<typeof MaskPeopleRows>;

const Host: Component<{ component: Component<RowsProps>; props: RowsProps }> = ComponentHost;

const UNNAMED = 'Not named in Immich';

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

function render(faces: AssetFace[], onpick = vi.fn()): void {
  component = mount(Host, {
    target,
    props: { component: MaskPeopleRows, props: { assetId: 'asset', faces, busy: false, onpick } }
  });
  flushSync();
}

function row(name: string): HTMLButtonElement {
  const button = target.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`);
  if (!button) throw new Error(`no row ${name}`);
  return button;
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
});
