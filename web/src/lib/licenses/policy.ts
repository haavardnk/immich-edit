import satisfies from 'spdx-satisfies';
import type { BundledPackage } from './thirdParty.ts';

export const UNDECLARED = 'SEE LICENSE FILE';

const ALLOWED = [
  '0BSD',
  'Apache-2.0',
  'Apache-2.0 WITH LLVM-exception',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'BSL-1.0',
  'CC0-1.0',
  'CDLA-Permissive-2.0',
  'ISC',
  'MIT',
  'MIT-0',
  'Unicode-3.0',
  'Unlicense',
  'Zlib'
];

interface Clarification {
  license: string;
  heading: string;
}

const CLARIFIED: Record<string, Clarification> = {
  'svelte-toolbelt': { license: 'MIT', heading: 'MIT License' }
};

function effectiveLicence(pkg: BundledPackage): string | undefined {
  if (pkg.license !== UNDECLARED) return pkg.license;
  const clarified = CLARIFIED[pkg.name];
  if (!clarified) return undefined;
  return pkg.texts.some((text) => text.startsWith(clarified.heading))
    ? clarified.license
    : undefined;
}

function allowed(license: string): boolean {
  try {
    return satisfies(license, ALLOWED);
  } catch {
    return false;
  }
}

export function refusedLicences(packages: BundledPackage[]): string[] {
  return packages.flatMap((pkg) => {
    const license = effectiveLicence(pkg);
    return license !== undefined && allowed(license)
      ? []
      : [`${pkg.name} ${pkg.version} (${pkg.license})`];
  });
}
