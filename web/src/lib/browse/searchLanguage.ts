const TRADITIONAL_CHINESE = new Set(['hant', 'tw', 'hk', 'mo']);

export function immichLanguage(tag: string): string {
  const [language = '', ...subtags] = tag.toLowerCase().split(/[-_]/);
  if (language === 'nb' || language === 'no') return 'nb-NO';
  if (language === 'zh') {
    return subtags.some((subtag) => TRADITIONAL_CHINESE.has(subtag)) ? 'zh-TW' : 'zh-CN';
  }
  if (language === 'sr' && !subtags.includes('latn')) return 'sr-Cyrl';
  if (language === 'pt' && subtags.includes('br')) return 'pt-BR';
  return language;
}
