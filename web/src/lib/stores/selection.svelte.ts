function marked(from: ReadonlySet<string>, ids: Iterable<string>, on: boolean): Set<string> {
  const next = new Set(from);
  for (const id of ids) {
    if (on) next.add(id);
    else next.delete(id);
  }
  return next;
}

export class SelectionStore {
  selected = $state(new Set<string>());
  mode = $state(false);
  anchorId: string | null = null;
  rangeBase = new Set<string>();
  #followAnchor: boolean;

  constructor({ followAnchor = false }: { followAnchor?: boolean } = {}) {
    this.#followAnchor = followAnchor;
  }

  get count(): number {
    return this.selected.size;
  }

  get active(): boolean {
    return this.selected.size > 0;
  }

  get selecting(): boolean {
    return this.mode || this.active;
  }

  enterMode = (): void => {
    this.mode = true;
  };

  exitMode = (): void => {
    this.mode = false;
  };

  anchorAt = (id: string): void => {
    this.anchorId = id;
    this.rangeBase = new Set(this.selected);
  };

  grab = (id: string): void => {
    if (!this.#followAnchor && this.has(id)) this.anchorAt(id);
    else this.toggle(id);
  };

  replace = (ids: Iterable<string>, anchorId?: string | null): void => {
    const next = new Set(ids);
    this.selected = next;
    this.anchorId = anchorId === undefined ? ([...next].at(-1) ?? null) : anchorId;
    this.rangeBase = new Set(next);
  };

  has = (id: string): boolean => this.selected.has(id);

  toggle = (id: string): void => this.setMany([id], !this.has(id));

  rangeTarget = (orderedIds: string[], toId: string): Set<string> => {
    const between = this.#between(orderedIds, toId);
    if (!between) return marked(this.selected, [toId], !this.has(toId));
    const on = !this.#followAnchor || this.rangeBase.has(this.anchorId ?? '');
    return marked(this.rangeBase, between, on);
  };

  range = (orderedIds: string[], toId: string): void => {
    if (this.#between(orderedIds, toId)) this.selected = this.rangeTarget(orderedIds, toId);
    else this.toggle(toId);
  };

  setMany = (ids: readonly string[], on: boolean): void => {
    this.replace(marked(this.selected, ids, on), ids.at(-1) ?? this.anchorId);
  };

  mark = (ids: readonly string[], on: boolean): void => {
    this.selected = marked(this.selected, ids, on);
    this.rangeBase = marked(this.rangeBase, ids, on);
  };

  forget = (ids: ReadonlySet<string>): void => {
    if (![...this.selected].some((id) => ids.has(id))) return;
    this.selected = new Set([...this.selected].filter((id) => !ids.has(id)));
    this.rangeBase = new Set([...this.rangeBase].filter((id) => !ids.has(id)));
    if (this.anchorId && ids.has(this.anchorId)) this.anchorId = null;
  };

  clear = (): void => {
    this.selected = new Set();
    this.mode = false;
    this.anchorId = null;
    this.rangeBase = new Set();
  };

  #between(orderedIds: string[], toId: string): string[] | null {
    const from = this.anchorId === null ? -1 : orderedIds.indexOf(this.anchorId);
    const to = orderedIds.indexOf(toId);
    return from < 0 || to < 0 ? null : orderedIds.slice(Math.min(from, to), Math.max(from, to) + 1);
  }
}

export const selection = new SelectionStore();
