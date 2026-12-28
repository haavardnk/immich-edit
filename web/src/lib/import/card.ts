import { installPlatform } from '#lib/pwa/installState.ts';
import { countOf } from '#lib/utils/plural.ts';

export interface CardFile {
  path: string;
  file: File;
}

export interface Card {
  name: string;
  files: CardFile[];
}

type Entry = FileSystemDirectoryHandle | FileSystemFileHandle;

interface PickerWindow {
  showDirectoryPicker?: (options: { id: string }) => Promise<FileSystemDirectoryHandle>;
}

interface Listing {
  values: () => AsyncIterable<Entry>;
}

function hidden(name: string): boolean {
  return name.startsWith('.');
}

export function canPickFolder(): boolean {
  return typeof (window as PickerWindow).showDirectoryPicker === 'function';
}

export function canChooseFolder(): boolean {
  return canPickFolder() || 'webkitdirectory' in HTMLInputElement.prototype;
}

export const FREE_COPIES =
  'Close this tab or the app to free the space the copies take on this device.';

export function copiesFirst(): boolean {
  return installPlatform(navigator.userAgent, navigator.maxTouchPoints) === 'ios';
}

export async function pickFolder(): Promise<Card | null> {
  try {
    const folder = await (window as PickerWindow).showDirectoryPicker?.({ id: 'import' });
    return folder ? await cardOf(folder) : null;
  } catch (e) {
    if (e instanceof DOMException && e.name === 'AbortError') return null;
    throw e;
  }
}

async function cardOf(folder: FileSystemDirectoryHandle): Promise<Card> {
  return { name: folder.name, files: await walk(folder, '') };
}

async function walk(folder: FileSystemDirectoryHandle, prefix: string): Promise<CardFile[]> {
  const files: CardFile[] = [];
  for await (const entry of (folder as unknown as Listing).values()) {
    if (hidden(entry.name)) continue;
    const path = `${prefix}${entry.name}`;
    if (entry.kind === 'directory') files.push(...(await walk(entry, `${path}/`)));
    else files.push({ path, file: await entry.getFile() });
  }
  return files;
}

export function cardFromInput(list: Iterable<File>): Card | null {
  const files = [...list];
  const root = files[0]?.webkitRelativePath.split('/')[0];
  if (files.length === 0) return null;
  if (!root) return looseFiles(files);
  return {
    name: root,
    files: files
      .map((file) => ({ path: file.webkitRelativePath.slice(root.length + 1), file }))
      .filter(({ path }) => !path.split('/').some(hidden))
  };
}

function looseFiles(files: readonly File[]): Card {
  const shown = files.filter((file) => !hidden(file.name));
  const paths = apart(shown.map((file) => file.name));
  return {
    name: countOf(shown.length, 'file'),
    files: shown.map((file, index) => ({ path: paths[index] ?? file.name, file }))
  };
}

function apart(names: readonly string[]): string[] {
  const seen = new Map<string, number>();
  return names.map((name) => {
    const key = name.toLowerCase();
    const count = (seen.get(key) ?? 0) + 1;
    seen.set(key, count);
    return count === 1 ? name : `Copy ${count}/${name}`;
  });
}

export async function cardFromDrop(data: DataTransfer): Promise<Card | null> {
  const roots = [...data.items].flatMap((item) => item.webkitGetAsEntry() ?? []);
  const loose = [...data.files];
  const folders = roots.filter((root) => root.isDirectory);
  if (folders.length === 0) return cardFromInput(loose);
  const [only] = roots;
  if (only && roots.length === 1) return { name: only.name, files: await walkEntry(only, '') };
  const paths = apart(roots.map((root) => root.name));
  const files = (
    await Promise.all(roots.map((root, index) => walkEntry(root, paths[index] ?? root.name)))
  ).flat();
  return { name: countOf(roots.length, 'dropped item'), files };
}

async function walkEntry(entry: FileSystemEntry, path: string): Promise<CardFile[]> {
  if (hidden(entry.name)) return [];
  if (entry.isFile) {
    const file = await new Promise<File>((resolve, reject) =>
      (entry as FileSystemFileEntry).file(resolve, reject)
    );
    return [{ path, file }];
  }
  const reader = (entry as FileSystemDirectoryEntry).createReader();
  const read = (): Promise<FileSystemEntry[]> =>
    new Promise((resolve, reject) => reader.readEntries(resolve, reject));
  const files: CardFile[] = [];
  for (let batch = await read(); batch.length > 0; batch = await read()) {
    for (const child of batch) {
      files.push(...(await walkEntry(child, path ? `${path}/${child.name}` : child.name)));
    }
  }
  return files;
}

export function readable(blob: Blob): Promise<boolean> {
  return blob.arrayBuffer().then(
    () => true,
    () => false
  );
}

export async function anyReadable(files: readonly File[]): Promise<boolean> {
  return (await Promise.all(files.map((file) => readable(file.slice(0, 1))))).some(Boolean);
}
