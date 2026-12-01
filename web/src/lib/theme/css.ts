import type { ResolvedTheme } from './types';

export function themeCss(themes: readonly ResolvedTheme[]): string {
  return themes
    .map((theme) => {
      const declarations = Object.entries(theme.tokens)
        .map(([name, value]) => `${name}:${value};`)
        .join('');
      const selector = theme.scheme === 'dark' ? ':root.dark,:root .dark' : ':root.light';
      return `${selector}{${declarations}}`;
    })
    .join('');
}
