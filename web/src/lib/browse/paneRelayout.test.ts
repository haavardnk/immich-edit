import { beforeEach, describe, expect, it, vi } from 'vitest';

type Box = { left: number; top: number; width: number; height: number };

const motion = vi.hoisted(() => ({
  animated: true,
  arrive: vi.fn(),
  fadeIn: vi.fn(),
  faded: vi.fn()
}));

vi.mock('#lib/browse/zoomFlight.ts', () => ({
  arrive: motion.arrive,
  fadeIn: motion.fadeIn,
  paddingBox: (element: { box: Box }) => element.box
}));

vi.mock('#lib/motion/photoGhost.ts', () => ({
  animated: () => motion.animated,
  boxOf: (element: { box: Box }) => element.box,
  copyPicture: (image: { id: string; naturalWidth: number; naturalHeight: number }) => ({
    id: image.id,
    width: image.naturalWidth,
    height: image.naturalHeight
  }),
  loaded: () => true,
  placeGhost: (picture: { id: string }, box: Box) => ({
    picture: picture.id,
    box,
    animate: () => {
      motion.faded(picture.id);
      return {};
    }
  }),
  settle: vi.fn(),
  timing: () => ({})
}));

import { PaneRelayout } from './paneRelayout';

type FakeImage = { id: string; box: Box; naturalWidth: number; naturalHeight: number };
type FakeSlot = { box: Box; dataset: { paneId?: string }; firstElementChild: null };

function boxAt(left: number, width = 100, height = 100): Box {
  return { left, top: 0, width, height };
}

function slot(id: string | null, box: Box): FakeSlot & { querySelectorAll: () => FakeImage[] } {
  const image = { id: id ?? 'track', box, naturalWidth: 100, naturalHeight: 100 };
  return {
    box,
    dataset: id ? { paneId: id } : {},
    firstElementChild: null,
    querySelectorAll: () => [image]
  };
}

function root(panes: string[], left = 0): ParentNode {
  const nodes = panes.map((id, index) => slot(id, boxAt(left + index * 200)));
  return {
    querySelectorAll: () => nodes,
    querySelector: () => null
  } as unknown as ParentNode;
}

function track(left = 0): ParentNode {
  const node = slot(null, boxAt(left, 400, 400));
  return {
    querySelectorAll: () => [],
    querySelector: () => node
  } as unknown as ParentNode;
}

beforeEach(() => {
  motion.animated = true;
  motion.arrive.mockClear();
  motion.fadeIn.mockClear();
  motion.faded.mockClear();
});

describe('PaneRelayout', () => {
  it('stays still on the first layout', () => {
    const relayout = new PaneRelayout();
    relayout.capture(true, root(['a', 'b']));
    relayout.land(['a', 'b'], true, root(['a', 'b']));
    expect(motion.arrive).not.toHaveBeenCalled();
    expect(motion.fadeIn).not.toHaveBeenCalled();
  });

  it('flies the kept pane into the track and fades the rest', () => {
    const relayout = new PaneRelayout();
    relayout.land(['a', 'b'], true, root(['a', 'b']));
    relayout.capture(true, root(['a', 'b']));
    relayout.land(['a'], true, track());

    expect(motion.arrive).toHaveBeenCalledOnce();
    const [, ghost, start, end] = motion.arrive.mock.calls[0]!;
    expect(ghost.picture).toBe('a');
    expect(start).toEqual(boxAt(0));
    expect(end).toEqual(boxAt(0, 400, 400));
    expect(motion.faded).toHaveBeenCalledExactlyOnceWith('b');
    expect(motion.fadeIn).not.toHaveBeenCalled();
  });

  it('flies the single photo into its pane and fades the new one in', () => {
    const relayout = new PaneRelayout();
    relayout.land(['a'], true, track());
    relayout.capture(true, track());
    relayout.land(['a', 'b'], true, root(['a', 'b']));

    expect(motion.arrive).toHaveBeenCalledOnce();
    expect(motion.arrive.mock.calls[0]![1].picture).toBe('track');
    expect(motion.fadeIn).toHaveBeenCalledOnce();
    expect(motion.faded).not.toHaveBeenCalled();
  });

  it('skips the flight while the loupe is closing or behind the editor', () => {
    const relayout = new PaneRelayout();
    relayout.land(['a', 'b'], true, root(['a', 'b']));
    relayout.capture(false, root(['a', 'b']));
    relayout.land(['a'], true, track());
    relayout.capture(true, track());
    relayout.land(['a', 'b'], false, root(['a', 'b']));

    expect(motion.arrive).not.toHaveBeenCalled();
    expect(motion.faded).not.toHaveBeenCalled();
  });

  it('skips the flight under reduced motion', () => {
    motion.animated = false;
    const relayout = new PaneRelayout();
    relayout.land(['a', 'b'], true, root(['a', 'b']));
    relayout.capture(true, root(['a', 'b']));
    relayout.land(['a'], true, track());

    expect(motion.arrive).not.toHaveBeenCalled();
  });
});
