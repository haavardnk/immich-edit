import { getJson, url } from './client';

export interface UserName {
  id: string;
  name: string;
  avatarColor?: string;
}

export function getUser(id: string): Promise<UserName> {
  return getJson(url`/api/users/${id}`, undefined, { silent: true });
}
