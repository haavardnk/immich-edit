import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { settleAnimations } from './animations';

type AxeResults = Awaited<ReturnType<AxeBuilder['analyze']>>;

export async function settledAxe(page: Page, scope?: string): Promise<AxeResults> {
  await settleAnimations(page);
  const builder = new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']);
  return (scope ? builder.include(scope) : builder).analyze();
}

export async function seriousViolations(page: Page): Promise<string[]> {
  const results = await settledAxe(page);
  return results.violations
    .filter((violation) => violation.impact === 'serious' || violation.impact === 'critical')
    .map((violation) => violation.id);
}

export async function nameMismatches(page: Page, scope?: string): Promise<string[]> {
  await settleAnimations(page);
  const builder = new AxeBuilder({ page }).withRules(['label-content-name-mismatch']);
  const results = await (scope ? builder.include(scope) : builder).analyze();
  return results.violations.flatMap((violation) =>
    violation.nodes.map((node) => node.target.join(' '))
  );
}
