import { observeSize } from '#lib/actions/observeSize.ts';
import {
  viewportGestures,
  type ViewportGestures,
  type ViewportGestureSpec
} from '#lib/gestures/viewportGestures.ts';
import type { Size } from '#lib/utils/geom.ts';
import {
  clampView,
  isZoomed,
  viewportMetrics,
  viewportTransform,
  type View
} from '#lib/utils/imageViewport.ts';
import { devicePixelRatio } from 'svelte/reactivity/window';

export interface PaneSource {
  natural: () => Size;
  sourceLong: () => number;
  view: () => View;
}

type Reactions = Omit<ViewportGestureSpec, 'element' | 'metrics' | 'view' | 'dragging'>;

export class PaneViewport {
  box = $state.raw<Size>({ w: 0, h: 0 });
  #element = $state.raw<HTMLElement | null>(null);
  #dragging = $state(false);
  #src: PaneSource;

  readonly dpr = $derived(Math.min(2, devicePixelRatio.current || 1));
  readonly metrics = $derived.by(() =>
    viewportMetrics(this.box, this.#src.natural(), this.#src.sourceLong(), this.dpr)
  );
  readonly zoomed = $derived.by(() => isZoomed(this.metrics, this.#src.view()));
  readonly shown = $derived.by(() => clampView(this.metrics, this.#src.view()));
  readonly transform = $derived(viewportTransform(this.metrics, this.shown));
  readonly label = $derived(this.zoomed ? 'Zoom out' : 'Zoom in');
  readonly cursor = $derived(
    !this.zoomed ? 'cursor-zoom-in' : this.#dragging ? 'cursor-grabbing' : 'cursor-grab'
  );

  constructor(src: PaneSource) {
    this.#src = src;
  }

  readonly target = {
    element: (): HTMLElement | null => this.#element,
    metrics: () => this.metrics,
    view: () => this.shown
  };

  attach = (element: HTMLElement): (() => void) => {
    this.#element = element;
    const size = observeSize(element, () => {
      this.box = { w: element.clientWidth, h: element.clientHeight };
    });
    return () => {
      size?.destroy?.();
      this.#element = null;
    };
  };

  gestures(reactions: Reactions): ViewportGestures {
    return viewportGestures({
      ...this.target,
      dragging: (active) => (this.#dragging = active),
      ...reactions
    });
  }
}
