export interface CullFold {
  inline: string;
  folded: string;
}

export const SELECTION_BAR = '@container/selection';
export const WIDE_TEXT = 'hidden @min-[72rem]/selection:inline';
export const ROOMY_TEXT = 'hidden @min-[56rem]/selection:inline';

export const SPLIT = {
  bar: 'data-split:flex-wrap',
  row: 'in-data-split:order-last in-data-split:basis-full in-data-split:px-0.5 in-data-split:pb-1',
  contents: 'in-data-split:contents',
  fill: 'in-data-split:min-w-0 in-data-split:grow',
  spread: 'in-data-split:flex-1',
  hidden: 'in-data-split:hidden',
  only: 'hidden in-data-split:inline-flex'
};

export const PILL = '@container/bulk';
export const PILL_FOLD: CullFold = {
  inline: 'hidden @min-[27.5rem]/bulk:flex',
  folded: '@min-[27.5rem]/bulk:hidden'
};

export const CULL_BAR = '@container/cull';
export const CULL_STARS: CullFold = { inline: 'flex', folded: 'hidden' };
export const CULL_LABELS: CullFold = {
  inline: 'hidden @min-[34rem]/cull:flex',
  folded: '@min-[34rem]/cull:hidden'
};
