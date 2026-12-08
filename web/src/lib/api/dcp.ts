import { getJson, sendBytes, sendJson, url } from './client';

export interface DcpMeta {
  id: string;
  name: string;
  camera_model: string | null;
  copyright: string | null;
  bundled: boolean;
  retired: boolean;
  size: number;
  created_at: string;
  replacement: string | null;
}

export async function listDcps(): Promise<DcpMeta[]> {
  return getJson<DcpMeta[]>('/api/dcp');
}

export async function matchDcp(model: string, make?: string | null): Promise<DcpMeta | null> {
  const params = new URLSearchParams({ model });
  if (make) params.set('make', make);
  return getJson<DcpMeta | null>(`/api/dcp/match?${params.toString()}`);
}

export async function fittingDcps(model: string, make?: string | null): Promise<string[]> {
  const params = new URLSearchParams({ model });
  if (make) params.set('make', make);
  return getJson<string[]>(`/api/dcp/fitting?${params.toString()}`);
}

export async function importDcp(name: string, bytes: Uint8Array): Promise<DcpMeta> {
  return sendBytes<DcpMeta>(url`/api/dcp?name=${name}`, bytes);
}

export async function deleteDcp(id: string): Promise<void> {
  await sendJson<void>('DELETE', url`/api/dcp/${id}`, undefined);
}
