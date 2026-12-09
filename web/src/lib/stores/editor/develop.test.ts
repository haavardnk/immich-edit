import { beforeEach, describe, expect, it, vi, type MockInstance } from 'vitest';
import { DEFAULT_COPY_SELECTION, selectionOf } from '#lib/editor/copyTools.ts';
import { keysFor } from '#lib/shortcuts/labels.ts';
import { clipboard } from '#lib/stores/clipboard.svelte.ts';
import { copyDialog } from '#lib/stores/copyDialog.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { neutralEdits, type Edits, type LensEdits } from '#lib/types/edits.ts';
import {
  autoAdjust,
  canPaste,
  canResetDevelop,
  copyEdits,
  pasteEdits,
  pasteOnly,
  resetDevelop,
  type DevelopCtx
} from './develop.svelte';

const api = vi.hoisted(() => ({
  autoEdits: vi.fn<(id: string, edits: unknown) => Promise<unknown>>()
}));

vi.mock('#lib/api/edits.ts', async (importOriginal) => ({
  ...(await importOriginal<typeof import('#lib/api/edits.ts')>()),
  autoEdits: api.autoEdits
}));

function edited(): Edits {
  const edits = neutralEdits();
  edits.basic.exposure_ev = 1;
  return edits;
}

function context(edits: Edits): DevelopCtx {
  return {
    assetId: 'asset-1',
    initialised: true,
    edits,
    saving: false,
    autoRunning: null,
    error: null,
    lensProfiles: { refit: vi.fn((lens: LensEdits) => Promise.resolve(lens)) },
    onLive: vi.fn(),
    onCommit: vi.fn(() => Promise.resolve())
  };
}

describe('develop feedback', () => {
  let push: MockInstance<typeof toasts.push>;

  beforeEach(() => {
    vi.restoreAllMocks();
    clipboard.clear();
    copyDialog.cancel();
    push = vi.spyOn(toasts, 'push').mockImplementation(() => undefined);
  });

  it.each([
    [
      'copy without edits',
      () => copyEdits(context(neutralEdits())),
      'This photo has no edits to copy'
    ],
    ['paste with nothing copied', () => pasteEdits(context(edited())), 'Nothing copied'],
    [
      'reset',
      () => resetDevelop(context(edited())),
      `Reset develop settings. Undo with ${keysFor('undo')}.`
    ]
  ])('%s toasts', async (_name, run, message) => {
    await run();
    expect(push).toHaveBeenCalledWith(expect.any(String), message);
  });

  it('confirms a copy only after the dialog copies', () => {
    copyEdits(context(edited()));
    expect(push).not.toHaveBeenCalled();

    copyDialog.confirm();

    expect(push).toHaveBeenCalledWith('success', 'Copied settings');
  });

  it('pastes as one history step and offers undo', async () => {
    clipboard.copy(edited(), { ...DEFAULT_COPY_SELECTION });
    const ctx = context(neutralEdits());

    await pasteEdits(ctx);

    expect(ctx.edits.basic.exposure_ev).toBe(1);
    expect(ctx.onCommit).toHaveBeenCalledWith('Paste');
    expect(push).toHaveBeenCalledWith('success', `Pasted settings. Undo with ${keysFor('undo')}.`);
  });

  it('names the tool the newest step changed when copying', () => {
    const after = edited();
    copyEdits(context(after), { before: neutralEdits(), after });
    expect(copyDialog.tools.touched).toBe('tone');
  });

  it('pastes only the tools checked in the paste dialog as one step', async () => {
    const source = edited();
    source.effects.grain_amount = 25;
    clipboard.copy(source, { ...DEFAULT_COPY_SELECTION });
    const ctx = context(neutralEdits());

    pasteOnly(ctx);
    expect(copyDialog.mode).toBe('paste');
    copyDialog.tools.pickOnly(['grain']);
    copyDialog.confirm();
    await vi.waitFor(() => expect(ctx.onCommit).toHaveBeenCalledWith('Paste'));

    expect(ctx.onCommit).toHaveBeenCalledTimes(1);
    expect(ctx.edits.effects.grain_amount).toBe(25);
    expect(ctx.edits.basic.exposure_ev).toBe(0);
  });

  it('pastes only what the clipboard holds', async () => {
    clipboard.copy(edited(), selectionOf(['hsl']));
    const ctx = context(neutralEdits());

    await pasteEdits(ctx);

    expect(ctx.edits.basic.exposure_ev).toBe(0);
    expect(ctx.lensProfiles.refit).not.toHaveBeenCalled();
  });

  it("refits pasted lens corrections to this photo's lens", async () => {
    const source = neutralEdits();
    source.lens.profile_lens = 'Sigma 35mm';
    source.lens.k1 = 0.5;
    clipboard.copy(source, selectionOf(['lens']));
    const ctx = context(neutralEdits());
    ctx.lensProfiles.refit = vi.fn((lens: LensEdits) => Promise.resolve({ ...lens, k1: 0.07 }));

    await pasteEdits(ctx);

    expect(ctx.lensProfiles.refit).toHaveBeenCalledWith(source.lens);
    expect(ctx.edits.lens.profile_lens).toBe('Sigma 35mm');
    expect(ctx.edits.lens.k1).toBe(0.07);
  });
});

describe('develop guards', () => {
  let push: MockInstance<typeof toasts.push>;

  beforeEach(() => {
    vi.restoreAllMocks();
    clipboard.clear();
    push = vi.spyOn(toasts, 'push').mockImplementation(() => undefined);
  });

  function saving(edits: Edits): DevelopCtx {
    return { ...context(edits), saving: true };
  }

  it.each([
    ['an unedited photo', () => context(neutralEdits())],
    ['a save in flight', () => saving(edited())],
    ['no photo', () => ({ ...context(edited()), assetId: null })]
  ])('does not reset %s', async (_name, make) => {
    const ctx = make();
    const before = ctx.edits;

    expect(canResetDevelop(ctx)).toBe(false);
    await resetDevelop(ctx);

    expect(ctx.edits).toBe(before);
    expect(ctx.onCommit).not.toHaveBeenCalled();
    expect(push).not.toHaveBeenCalled();
  });

  it('does not paste while a save is in flight', async () => {
    clipboard.copy(edited(), { ...DEFAULT_COPY_SELECTION });
    const ctx = saving(neutralEdits());

    expect(canPaste(ctx)).toBe(false);
    await pasteEdits(ctx);

    expect(ctx.edits.basic.exposure_ev).toBe(0);
    expect(ctx.onCommit).not.toHaveBeenCalled();
    expect(push).not.toHaveBeenCalled();
  });

  it('drops a paste whose photo changed while its lens refit loaded', async () => {
    clipboard.copy(edited(), { ...DEFAULT_COPY_SELECTION });
    const ctx = context(neutralEdits());
    ctx.lensProfiles.refit = vi.fn((lens: LensEdits) => {
      ctx.assetId = 'asset-2';
      return Promise.resolve(lens);
    });

    await pasteEdits(ctx);

    expect(ctx.edits.basic.exposure_ev).toBe(0);
    expect(ctx.onCommit).not.toHaveBeenCalled();
    expect(push).not.toHaveBeenCalled();
  });

  it('allows paste only with something copied', () => {
    const ctx = context(neutralEdits());
    expect(canPaste(ctx)).toBe(false);

    clipboard.copy(edited(), { ...DEFAULT_COPY_SELECTION });

    expect(canPaste(ctx)).toBe(true);
    expect(canResetDevelop(context(edited()))).toBe(true);
  });
});

describe('auto', () => {
  it('runs one section as its own history step and clears the busy state', async () => {
    const suggested = neutralEdits();
    suggested.tone.highlights = -30;
    suggested.basic.clarity = 9;
    api.autoEdits.mockResolvedValue(suggested);
    const ctx = context(neutralEdits());

    const running = autoAdjust(ctx, 'tone');
    expect(ctx.autoRunning).toBe('tone');
    await running;

    expect(ctx.edits.tone.highlights).toBe(-30);
    expect(ctx.edits.basic.clarity).toBe(0);
    expect(ctx.onCommit).toHaveBeenCalledWith('Auto Tone');
    expect(ctx.autoRunning).toBeNull();
  });

  it('ignores a second Auto while one is analysing', async () => {
    api.autoEdits.mockReset();
    const ctx = { ...context(neutralEdits()), autoRunning: 'all' as const };
    await autoAdjust(ctx, 'tone');
    expect(api.autoEdits).not.toHaveBeenCalled();
    expect(ctx.autoRunning).toBe('all');
  });
});
