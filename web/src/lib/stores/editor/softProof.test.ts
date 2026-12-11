import { exportSettings } from '#lib/panels/export/exportSettings.svelte.ts';
import { editor } from '#lib/stores/editor.svelte.ts';
import { afterEach, describe, expect, it } from 'vitest';

afterEach(() => {
  editor.softProof = false;
  editor.gamutWarn = false;
  exportSettings.form.colorSpace = 'srgb';
});

describe('soft proof', () => {
  it('proofs the export colour space and follows it', () => {
    exportSettings.form.colorSpace = 'adobergb';
    expect(editor.proofSpace).toBeNull();
    editor.toggleSoftProof();
    expect(editor.proofSpace).toBe('adobergb');
    exportSettings.form.colorSpace = 'prophoto';
    expect(editor.proofSpace).toBe('prophoto');
  });

  it('turns proofing on with the gamut warning', () => {
    editor.toggleGamutWarn();
    expect(editor.softProof).toBe(true);
    expect(editor.gamutWarn).toBe(true);
  });

  it('clears the gamut warning when proofing stops', () => {
    editor.toggleGamutWarn();
    editor.toggleSoftProof();
    expect(editor.softProof).toBe(false);
    expect(editor.gamutWarn).toBe(false);
    expect(editor.proofSpace).toBeNull();
  });
});
