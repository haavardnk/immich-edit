import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import type { Plugin, Rolldown } from 'vite';
import { refusedLicences, UNDECLARED } from './policy.ts';

export interface BundledPackage {
  name: string;
  version: string;
  license: string;
  author?: string;
  texts: string[];
}

interface PackageJson {
  name?: string;
  version?: string;
  license?: string | { type?: string };
  author?: string | { name?: string };
}

const NODE_MODULES = '/node_modules/';
const LICENSE_FILE = /^(licen[cs]e|copying|notice)([.\-_].*)?$/i;
const RULE = '-'.repeat(80);

function locatePackage(path: string): { root: string; name: string } | undefined {
  const clean = path.replace(/\\/g, '/').split('?')[0] ?? '';
  const at = clean.lastIndexOf(NODE_MODULES);
  if (at < 0) return undefined;
  const base = at + NODE_MODULES.length;
  const parts = clean.slice(base).split('/');
  const depth = parts[0]?.startsWith('@') ? 2 : 1;
  if (parts.length <= depth) return undefined;
  const name = parts.slice(0, depth).join('/');
  return { root: clean.slice(0, base) + name, name };
}

export function packageRoot(id: string): string | undefined {
  return locatePackage(id)?.root;
}

export function sourceMapPackages(file: string): string[] {
  const map = `${file}.map`;
  if (!existsSync(map)) return [];
  const { sources } = JSON.parse(readFileSync(map, 'utf8')) as { sources?: string[] };
  const names = (sources ?? []).flatMap((source) => locatePackage(`/${source}`)?.name ?? []);
  return [...new Set(names)];
}

export function readPackage(root: string): BundledPackage {
  const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')) as PackageJson;
  const license = typeof pkg.license === 'string' ? pkg.license : pkg.license?.type;
  const author = typeof pkg.author === 'string' ? pkg.author : pkg.author?.name;
  const texts = readdirSync(root)
    .filter((file) => LICENSE_FILE.test(file))
    .sort()
    .map((file) => readFileSync(join(root, file), 'utf8').trim());
  if (!pkg.name || !pkg.version || (!license && texts.length === 0)) {
    throw new Error(`${root} has no name, version or licence`);
  }
  return {
    name: pkg.name,
    version: pkg.version,
    license: license ?? UNDECLARED,
    author: texts.length === 0 ? author : undefined,
    texts
  };
}

export function installedRoot(from: string, name: string): string {
  for (let dir = from; ; dir = dirname(dir)) {
    const candidate = join(dir, 'node_modules', name);
    if (existsSync(join(candidate, 'package.json'))) return candidate;
    if (dirname(dir) === dir) throw new Error(`${name}, bundled by ${from}, is not installed`);
  }
}

const byNameAndVersion = (a: BundledPackage, b: BundledPackage) => {
  const left = `${a.name}@${a.version}`;
  const right = `${b.name}@${b.version}`;
  return left < right ? -1 : left > right ? 1 : 0;
};

export function formatNotices(packages: BundledPackage[]): string {
  const unique = new Map(packages.map((pkg) => [`${pkg.name}@${pkg.version}`, pkg]));
  const blocks = [...unique.values()]
    .sort(byNameAndVersion)
    .map((pkg) =>
      [
        `${pkg.name} ${pkg.version}`,
        `License: ${pkg.license}`,
        ...(pkg.author ? [`Copyright: ${pkg.author}`] : []),
        ...pkg.texts
      ].join('\n\n')
    );
  return (
    [
      'Third-party software bundled into the immich-edit web app, with its licence notices.',
      ...blocks
    ].join(`\n\n${RULE}\n\n`) + '\n'
  );
}

export function thirdPartyNotices(
  fileName: string,
  extraPackages: string[]
): { client: Plugin; worker: Plugin } {
  const require = createRequire(import.meta.url);
  const extras = extraPackages.map((name) => dirname(require.resolve(`${name}/package.json`)));
  const roots = new Set<string>();
  const files = new Set<string>();
  const add = (id: string) => {
    const found = locatePackage(id);
    if (!found) return;
    roots.add(found.root);
    const file = id.split('?')[0] ?? id;
    if (files.has(file)) return;
    files.add(file);
    for (const name of sourceMapPackages(file)) {
      if (name !== found.name) roots.add(installedRoot(found.root, name));
    }
  };
  const collect = (bundle: Rolldown.OutputBundle) => {
    for (const output of Object.values(bundle)) {
      if (output.type === 'chunk') output.moduleIds.forEach(add);
    }
  };
  return {
    worker: {
      name: 'third-party-notices-worker',
      apply: 'build',
      generateBundle(_, bundle) {
        collect(bundle);
      }
    },
    client: {
      name: 'third-party-notices',
      apply: 'build',
      applyToEnvironment: (environment) => environment.name === 'client',
      generateBundle(_, bundle) {
        collect(bundle);
        const packages = [...roots, ...extras].map(readPackage);
        const refused = refusedLicences(packages);
        if (refused.length > 0) {
          throw new Error(`Bundled licences outside the policy: ${refused.join(', ')}`);
        }
        const source = formatNotices(packages);
        this.emitFile({ type: 'asset', fileName, source });
      }
    }
  };
}
