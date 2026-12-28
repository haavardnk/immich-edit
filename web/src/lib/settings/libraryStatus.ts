import type { ExternalLibrary, LibraryPath, PathCheck } from '#lib/api/libraries.ts';
import { formatSize } from '#lib/utils/models.ts';
import {
  mdiAccountOutline,
  mdiAlertCircleOutline,
  mdiCheck,
  mdiFolderOutline,
  mdiLockOutline
} from '@mdi/js';

export interface LibraryStatus {
  label: string;
  color: 'success' | 'warning' | 'danger' | 'secondary';
  icon: string;
}

export interface LibraryFolder {
  library: ExternalLibrary;
  entry: LibraryPath;
}

export interface FolderFix {
  id: string;
  folders: [LibraryFolder, ...LibraryFolder[]];
}

export function folderFixes(folders: readonly LibraryFolder[]): FolderFix[] {
  const fixes = new Map<string, FolderFix['folders']>();
  for (const folder of folders) {
    const { library, entry } = folder;
    if (entry.status === 'ready') continue;
    const shared = entry.status === 'not_mounted' || entry.status === 'read_only';
    const id = shared ? entry.status : `${library.id}:${entry.path}`;
    const others = fixes.get(id);
    fixes.set(id, others ? [...others, folder] : [folder]);
  }
  return [...fixes].map(([id, folders]) => ({ id, folders }));
}

export function mountFolders(paths: readonly string[]): string[] {
  const mounts = new Map<string, string[]>();
  for (const path of paths) {
    const parts = path.split('/').filter(Boolean);
    const top = parts[0] ?? '';
    const shared = mounts.get(top) ?? parts;
    const end = shared.findIndex((part, index) => part !== parts[index]);
    mounts.set(top, end < 0 ? shared : shared.slice(0, end));
  }
  return [...mounts.values()].map((parts) => `/${parts.join('/')}`);
}

export function libraryStatus(check: PathCheck): LibraryStatus {
  switch (check.status) {
    case 'ready':
      return { label: `Ready · ${formatSize(check.free)} free`, color: 'success', icon: mdiCheck };
    case 'not_mounted':
      return { label: 'Not mounted', color: 'secondary', icon: mdiFolderOutline };
    case 'read_only':
      return { label: 'Read-only', color: 'warning', icon: mdiLockOutline };
    case 'no_permission':
      return { label: 'No permission', color: 'warning', icon: mdiLockOutline };
    case 'other_folder':
      return { label: 'Another folder', color: 'danger', icon: mdiAlertCircleOutline };
    case 'owner_needed':
      return { label: 'Waiting for owner', color: 'secondary', icon: mdiAccountOutline };
    case 'empty':
      return { label: 'Empty', color: 'secondary', icon: mdiFolderOutline };
    case 'app_data':
      return { label: 'Not allowed', color: 'danger', icon: mdiAlertCircleOutline };
    case 'failed':
      return { label: 'Check failed', color: 'danger', icon: mdiAlertCircleOutline };
  }
}

export function missingGroup(folder: string | null, process: string): string | null {
  const group = folder?.split(':')[1];
  return group && group !== process.split(':')[1] ? group : null;
}
