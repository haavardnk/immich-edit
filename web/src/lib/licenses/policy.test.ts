import { describe, expect, it } from 'vitest';
import { refusedLicences, UNDECLARED } from './policy.ts';

const pkg = (name: string, license: string, texts: string[] = []) => ({
  name,
  version: '1.0.0',
  license,
  texts
});

describe('refusedLicences', () => {
  it.each([
    ['a permissive licence', pkg('a', 'MIT')],
    ['a choice with one allowed licence', pkg('a', '(MIT OR GPL-3.0-only)')],
    ['an allowed licence with its exception', pkg('a', 'Apache-2.0 WITH LLVM-exception')],
    [
      'a clarified package with its licence file',
      pkg('svelte-toolbelt', UNDECLARED, ['MIT License\n\nCopyright'])
    ]
  ])('allows %s', (_name, bundled) => {
    expect(refusedLicences([bundled])).toEqual([]);
  });

  it.each([
    ['a copyleft licence', pkg('a', 'GPL-3.0-only')],
    ['a conjunction with a refused licence', pkg('a', 'MIT AND LGPL-2.1-only')],
    ['a string that is not SPDX', pkg('a', 'Custom terms')],
    ['an undeclared licence', pkg('a', UNDECLARED, ['MIT License'])],
    ['a clarified package whose file changed', pkg('svelte-toolbelt', UNDECLARED, ['ISC License'])]
  ])('refuses %s', (_name, bundled) => {
    expect(refusedLicences([bundled])).toEqual([`${bundled.name} 1.0.0 (${bundled.license})`]);
  });
});
