import { sendJson, url } from './client';

export type PathCheck =
  | { status: 'ready'; free: number }
  | { status: 'no_permission'; folder: string | null; process: string }
  | { status: 'other_folder'; known: number }
  | { status: 'failed'; message: string }
  | { status: 'not_mounted' | 'read_only' | 'owner_needed' | 'empty' | 'app_data' };

export type LibraryPath = { path: string } & PathCheck;

export interface ExternalLibrary {
  id: string;
  name: string;
  owner: string;
  mine: boolean;
  paths: LibraryPath[];
}

export interface LibraryList {
  listed: boolean;
  libraries: ExternalLibrary[];
}

export function checkLibraries(): Promise<LibraryList> {
  return sendJson<LibraryList>('POST', '/api/libraries/check', undefined);
}

export async function confirmLibrary(id: string): Promise<void> {
  await sendJson<void>('POST', url`/api/libraries/${id}/confirm`, undefined);
}
