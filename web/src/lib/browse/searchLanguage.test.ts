import { describe, expect, it } from 'vitest';
import { immichLanguage } from './searchLanguage';

describe('immichLanguage', () => {
  it.each([
    ['en-US', 'en'],
    ['de', 'de'],
    ['nb', 'nb-NO'],
    ['nb-NO', 'nb-NO'],
    ['no', 'nb-NO'],
    ['nn-NO', 'nn'],
    ['zh', 'zh-CN'],
    ['zh-SG', 'zh-CN'],
    ['zh-Hans-CN', 'zh-CN'],
    ['zh-TW', 'zh-TW'],
    ['zh-HK', 'zh-TW'],
    ['zh-Hant', 'zh-TW'],
    ['sr', 'sr-Cyrl'],
    ['sr-RS', 'sr-Cyrl'],
    ['sr-Latn-RS', 'sr'],
    ['pt-BR', 'pt-BR'],
    ['pt-PT', 'pt'],
    ['PT_br', 'pt-BR']
  ])('maps the browser tag %s to the Immich code %s', (tag, code) => {
    expect(immichLanguage(tag)).toBe(code);
  });
});
