import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Plugin, Rolldown } from 'vite';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  formatNotices,
  installedRoot,
  packageRoot,
  readPackage,
  sourceMapPackages,
  thirdPartyNotices
} from './thirdParty.ts';

describe('packageRoot', () => {
  it('finds the innermost package of a module', () => {
    expect(packageRoot('/w/node_modules/a/node_modules/b/dist/index.js')).toBe(
      '/w/node_modules/a/node_modules/b'
    );
  });

  it('keeps the scope of a scoped package', () => {
    expect(packageRoot('/w/node_modules/@immich/ui/dist/index.js?v=1')).toBe(
      '/w/node_modules/@immich/ui'
    );
  });

  it('ignores app modules', () => {
    expect(packageRoot('/w/src/lib/render/host.ts')).toBeUndefined();
  });
});

describe('package tree', () => {
  let root: string;

  beforeEach(() => {
    root = mkdtempSync(join(tmpdir(), 'notices-'));
  });

  afterEach(() => {
    rmSync(root, { recursive: true, force: true });
  });

  const write = (files: Record<string, string>) => {
    for (const [file, text] of Object.entries(files)) {
      mkdirSync(join(root, file, '..'), { recursive: true });
      writeFileSync(join(root, file), text);
    }
  };

  const manifest = (fields: Record<string, unknown>) => JSON.stringify(fields);

  it('reads the licence and every notice file at the package root', () => {
    write({
      'package.json': manifest({
        name: 'a',
        version: '1.0.0',
        license: 'Apache-2.0',
        author: 'A'
      }),
      'LICENSE.txt': 'Apache text\n',
      NOTICE: 'Copyright A\n',
      'README.md': 'readme',
      'docs/LICENSE': 'nested'
    });
    expect(readPackage(root)).toEqual({
      name: 'a',
      version: '1.0.0',
      license: 'Apache-2.0',
      author: undefined,
      texts: ['Apache text', 'Copyright A']
    });
  });

  it('names the author when a package ships no licence file', () => {
    write({
      'package.json': manifest({
        name: 'b',
        version: '2.0.0',
        license: { type: 'MIT' },
        author: { name: 'B Author' }
      })
    });
    expect(readPackage(root)).toMatchObject({ license: 'MIT', author: 'B Author', texts: [] });
  });

  it('refuses a package with neither a licence field nor a licence file', () => {
    write({ 'package.json': manifest({ name: 'c', version: '3.0.0' }) });
    expect(() => readPackage(root)).toThrow('has no name, version or licence');
  });

  it('finds the packages a prebuilt bundle names in its sourcemap', () => {
    write({
      'node_modules/app/package.json': manifest({ name: 'app', version: '1.0.0', license: 'MIT' }),
      'node_modules/app/dist/app.mjs': '',
      'node_modules/app/dist/app.mjs.map': JSON.stringify({
        sources: [
          '../src/app.ts',
          '../node_modules/inner/index.js',
          'node_modules/@scope/pkg/lib/a.js',
          '../node_modules/inner/other.js'
        ]
      }),
      'node_modules/app/node_modules/inner/package.json': manifest({
        name: 'inner',
        version: '2.0.0',
        license: 'ISC'
      }),
      'node_modules/@scope/pkg/package.json': manifest({
        name: '@scope/pkg',
        version: '1.0.0',
        license: 'BSD-3-Clause'
      })
    });
    const app = join(root, 'node_modules/app');
    expect(sourceMapPackages(join(app, 'dist/app.mjs'))).toEqual(['inner', '@scope/pkg']);
    expect(sourceMapPackages(join(app, 'package.json'))).toEqual([]);
    expect(installedRoot(app, 'inner')).toBe(join(app, 'node_modules/inner'));
    expect(installedRoot(app, '@scope/pkg')).toBe(join(root, 'node_modules/@scope/pkg'));
    expect(() => installedRoot(app, 'gone')).toThrow('gone, bundled by');
  });
});

describe('formatNotices', () => {
  it('lists each package version once, sorted by name', () => {
    const mit = { license: 'MIT', texts: ['MIT text'] };
    const text = formatNotices([
      { name: 'zeta', version: '1.0.0', ...mit },
      { name: 'alpha', version: '2.0.0', ...mit },
      { name: 'zeta', version: '1.0.0', ...mit }
    ]);
    expect(text.match(/^(alpha|zeta) /gm)).toEqual(['alpha ', 'zeta ']);
    expect(text).toContain('alpha 2.0.0\n\nLicense: MIT\n\nMIT text');
    expect(text.endsWith('MIT text\n')).toBe(true);
  });
});

describe('thirdPartyNotices', () => {
  const run = (hook: Plugin['generateBundle'], context: object, bundle: object) => {
    if (typeof hook !== 'function') throw new Error('generateBundle is not a function');
    void hook.call(context as never, {} as never, bundle as Rolldown.OutputBundle, false);
  };

  const chunk = (...moduleIds: string[]) => ({ type: 'chunk', moduleIds });

  it('writes the packages of client and worker chunks into one asset', () => {
    const modules = join(process.cwd(), 'node_modules');
    const notices = thirdPartyNotices('licenses/web.txt', []);
    run(notices.worker.generateBundle, {}, { w: chunk(`${modules}/uuid/dist/index.js`) });
    const emitted: { fileName: string; source: string }[] = [];
    run(
      notices.client.generateBundle,
      { emitFile: (file: { fileName: string; source: string }) => emitted.push(file) },
      { c: chunk(`${modules}/luxon/src/luxon.js`, '/w/src/app.ts'), a: { type: 'asset' } }
    );
    expect(emitted.map((file) => file.fileName)).toEqual(['licenses/web.txt']);
    expect(emitted[0]?.source.match(/^(luxon|uuid) /gm)).toEqual(['luxon ', 'uuid ']);
  });

  it('adds the packages inside a prebuilt bundle', () => {
    const modules = join(process.cwd(), 'node_modules');
    const notices = thirdPartyNotices('licenses/web.txt', []);
    let source = '';
    run(
      notices.client.generateBundle,
      { emitFile: (file: { source: string }) => (source = file.source) },
      { c: chunk(`${modules}/maplibre-gl/dist/maplibre-gl.mjs`) }
    );
    expect(source).toMatch(/^maplibre-gl /m);
    expect(source).toMatch(/^earcut /m);
    expect(source).not.toMatch(/^@types\/geojson /m);
  });

  it('fails the build on a bundled licence outside the policy', () => {
    const root = mkdtempSync(join(tmpdir(), 'notices-'));
    try {
      const gpl = join(root, 'node_modules/gpl');
      mkdirSync(gpl, { recursive: true });
      writeFileSync(
        join(gpl, 'package.json'),
        JSON.stringify({ name: 'gpl', version: '1.0.0', license: 'GPL-3.0-only' })
      );
      const notices = thirdPartyNotices('licenses/web.txt', []);
      const emitted: unknown[] = [];
      expect(() =>
        run(
          notices.client.generateBundle,
          { emitFile: (file: unknown) => emitted.push(file) },
          { c: chunk(join(gpl, 'index.js')) }
        )
      ).toThrow('Bundled licences outside the policy: gpl 1.0.0 (GPL-3.0-only)');
      expect(emitted).toEqual([]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('runs only in the client environment', () => {
    const { client } = thirdPartyNotices('licenses/web.txt', []);
    const applies = client.applyToEnvironment;
    if (typeof applies !== 'function') throw new Error('applyToEnvironment is not a function');
    const environment = (name: string) => ({ name }) as unknown as Parameters<typeof applies>[0];
    expect(applies(environment('client'))).toBe(true);
    expect(applies(environment('serviceWorker'))).toBe(false);
    expect(applies(environment('ssr'))).toBe(false);
  });
});
