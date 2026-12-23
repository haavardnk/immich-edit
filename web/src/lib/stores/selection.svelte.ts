export class SelectionStore {
  selected = $state(new Set<string>());
  mode = $state(false);
  anchorId: string | null = null;
  rangeBase = new Set<string>();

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

  replace = (ids: Iterable<string>, anchorId?: string | null): void => {
    const next = new Set(ids);
    this.selected = next;
    this.anchorId = anchorId === undefined ? ([...next].at(-1) ?? null) : anchorId;
    this.rangeBase = new Set(next);
  };

  has = (id: string): boolean => this.selected.has(id);

  toggle = (id: string): void => {
    const next = new Set(this.selected);
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    this.selected = next;
    this.anchorId = id;
    this.rangeBase = new Set(next);
  };

  rangeTarget = (orderedIds: string[], toId: string): Set<string> => {
    if (!this.anchorId) {
      const next = new Set(this.selected);
      if (next.has(toId)) next.delete(toId);
      else next.add(toId);
      return next;
    }
    const anchorIndex = orderedIds.indexOf(this.anchorId);
    const targetIndex = orderedIds.indexOf(toId);
    if (anchorIndex < 0 || targetIndex < 0) {
      const next = new Set(this.selected);
      if (next.has(toId)) next.delete(toId);
      else next.add(toId);
      return next;
    }
    const start = Math.min(anchorIndex, targetIndex);
    const end = Math.max(anchorIndex, targetIndex);
    const next = new Set(this.rangeBase);
    for (const id of orderedIds.slice(start, end + 1)) next.add(id);
    return next;
  };

  range = (orderedIds: string[], toId: string): void => {
    if (!this.anchorId) {
      this.toggle(toId);
      return;
    }
    const a = orderedIds.indexOf(this.anchorId);
    const b = orderedIds.indexOf(toId);
    if (a < 0 || b < 0) {
      this.toggle(toId);
      return;
    }
    this.selected = this.rangeTarget(orderedIds, toId);
  };

  setMany = (ids: readonly string[], on: boolean): void => {
    const next = new Set(this.selected);
    for (const id of ids) {
      if (on) next.add(id);
      else next.delete(id);
    }
    this.selected = next;
    this.anchorId = ids.at(-1) ?? this.anchorId;
    this.rangeBase = new Set(next);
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
}

export const selection = new SelectionStore();
