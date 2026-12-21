import { immichCapabilities } from '#lib/stores/immichCapabilities.svelte.ts';

export type TextField = 'filename' | 'description' | 'path' | 'ocr';
export type SearchMode = 'context' | TextField;

export type SearchModeOption = { mode: SearchMode; label: string };

export const SEARCH_MODES: readonly SearchModeOption[] = [
  { mode: 'context', label: 'Context' },
  { mode: 'filename', label: 'File name' },
  { mode: 'description', label: 'Description' },
  { mode: 'path', label: 'Full path or folder' },
  { mode: 'ocr', label: 'OCR' }
];

const MEDIA_EXT =
  /\.(arw|cr2|cr3|crw|dng|nef|nrw|raf|orf|rw2|pef|srw|3fr|iiq|x3f|jpg|jpeg|png|heic|heif|avif|webp|jxl|gif|tif|tiff|mp|mov|mp4|m4v|avi|mts|3gp)$/i;
const CAMERA_NAME = /^_?[a-z]{1,5}(?:_[a-z])?_?\d{3,}(?:[_-][a-z0-9]+)*$/i;
const NUMBERED_NAME = /^\d{3,}(?:[_-]\d+)*$/;

export function looksLikeFilename(query: string): boolean {
  const q = query.trim();
  if (!q || /\s/.test(q)) return false;
  return MEDIA_EXT.test(q) || CAMERA_NAME.test(q) || NUMBERED_NAME.test(q);
}

export function searchModeAvailable(mode: SearchMode): boolean {
  if (mode === 'context') return immichCapabilities.smartSearch;
  if (mode === 'ocr') return immichCapabilities.ocr;
  return true;
}

export function resolveSearchMode(query: string, explicit: string | null): SearchMode {
  const chosen = SEARCH_MODES.find(({ mode }) => mode === explicit)?.mode;
  if (chosen && searchModeAvailable(chosen)) return chosen;
  return looksLikeFilename(query) || !immichCapabilities.smartSearch ? 'filename' : 'context';
}
