import type { ExifInfo } from '#lib/types/asset.ts';

export const DEFAULT_FILENAME_TEMPLATE = '{name}_edit';
export const PRESET_FILENAME_TEMPLATE = '{name}_{preset}';
export const ORIGINAL_FILENAME_TEMPLATE = '{name}';

const MAX_TEMPLATE_CHARS = 64;
const FALLBACK_STEM = 'export';
const UNDATED = 'undated';
const RESERVED = '/\\:*?"<>|';
const RFC3339 = /^(\d{4}-\d{2}-\d{2})T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$/i;

type Token = 'name' | 'date' | 'seq' | 'preset';
type Part = { text: string } | { token: Token };

export interface NameRules {
  fallback: string;
  tokens: Partial<Record<Token, string>>;
}

export const EXPORT_NAMES: NameRules = {
  fallback: DEFAULT_FILENAME_TEMPLATE,
  tokens: {
    name: 'Original name',
    date: 'Capture date',
    seq: 'Number in batch',
    preset: 'Preset name'
  }
};

export const IMPORT_NAMES: NameRules = {
  fallback: ORIGINAL_FILENAME_TEMPLATE,
  tokens: { name: 'Original name', date: 'Capture date', seq: 'Number in import' }
};

export interface TemplateEdit {
  value: string;
  caret: number;
}

export interface NameContext {
  original: string;
  date: string | null;
  position: number;
  total: number;
  preset?: string | null;
}

function isToken(value: string, { tokens }: NameRules): value is Token {
  return Object.hasOwn(tokens, value);
}

function forbidden(char: string): boolean {
  const code = char.codePointAt(0) ?? 0;
  return code <= 0x1f || (code >= 0x7f && code <= 0x9f) || RESERVED.includes(char);
}

function parse(raw: string, rules: NameRules): Part[] {
  const source = raw.trim() || rules.fallback;
  if ([...source].length > MAX_TEMPLATE_CHARS) throw new Error('Filename template is too long');
  if ([...source].some(forbidden)) {
    throw new Error('Filename template contains a character that is not allowed in file names');
  }
  const parts: Part[] = [];
  let rest = source;
  let at = rest.search(/[{}]/);
  while (at >= 0) {
    if (at > 0) parts.push({ text: rest.slice(0, at) });
    if (rest[at] === '}') throw new Error('Filename template has an unmatched }');
    const close = rest.indexOf('}', at);
    if (close < 0) throw new Error('Filename template has an unmatched {');
    const name = rest.slice(at + 1, close);
    if (!isToken(name, rules)) throw new Error(`Unknown filename token {${name}}`);
    parts.push({ token: name });
    rest = rest.slice(close + 1);
    at = rest.search(/[{}]/);
  }
  if (rest) parts.push({ text: rest });
  return parts;
}

export function templateError(raw: string, rules = EXPORT_NAMES): string | null {
  try {
    parse(raw, rules);
    return null;
  } catch (e) {
    return e instanceof Error ? e.message : String(e);
  }
}

function cleanName(name: string): string {
  return [...name].map((char) => (forbidden(char) ? '_' : char)).join('');
}

function cleanStem(original: string): string {
  const dot = original.lastIndexOf('.');
  return cleanName(dot < 0 ? original : original.slice(0, dot));
}

function renderPart(part: Part, ctx: NameContext): string {
  if ('text' in part) return part.text;
  if (part.token === 'name') return cleanStem(ctx.original);
  if (part.token === 'date') return ctx.date ?? UNDATED;
  if (part.token === 'preset') return ctx.preset ? cleanName(ctx.preset) : '';
  return String(ctx.position).padStart(String(Math.max(1, ctx.total)).length, '0');
}

export function renderTemplate(raw: string, ctx: NameContext, rules = EXPORT_NAMES): string {
  const rendered = parse(raw, rules)
    .map((part) => renderPart(part, ctx))
    .join('')
    .replace(/^[\s.]+|[\s.]+$/g, '');
  return rendered || FALLBACK_STEM;
}

export function insertToken(
  template: string,
  token: string,
  start: number | null,
  end: number | null
): TemplateEdit {
  const from = Math.min(start ?? template.length, template.length);
  const to = Math.min(Math.max(end ?? from, from), template.length);
  return {
    value: template.slice(0, from) + token + template.slice(to),
    caret: from + token.length
  };
}

export function captureDate(asset: {
  localDateTime?: string | null;
  exifInfo: ExifInfo | null;
  fileCreatedAt: string | null;
}): string | null {
  const candidates = [asset.localDateTime, asset.exifInfo?.dateTimeOriginal, asset.fileCreatedAt];
  for (const value of candidates) {
    const match = value ? RFC3339.exec(value) : null;
    if (match?.[1]) return match[1];
  }
  return null;
}
