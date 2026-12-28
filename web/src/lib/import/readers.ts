import { ReaderHost } from '#lib/import/reader/host.ts';
import type { ReadShot } from '#lib/import/reader/shot.ts';

const WORKERS = 4;

export interface Readers {
  shot: (blob: Blob) => Promise<ReadShot>;
  sha1: (blob: Blob) => Promise<string>;
}

let hosts: ReaderHost[] = [];
let turn = 0;

function next(): ReaderHost {
  if (hosts.length === 0) hosts = Array.from({ length: WORKERS }, () => new ReaderHost());
  turn = (turn + 1) % hosts.length;
  if (hosts[turn]?.broken) hosts[turn] = new ReaderHost();
  return hosts[turn] as ReaderHost;
}

async function ask<T>(call: (host: ReaderHost) => Promise<T>): Promise<T> {
  const host = next();
  try {
    return await call(host);
  } catch (e) {
    if (!host.broken) throw e;
    return call(next());
  }
}

export const readers: Readers = {
  shot: (blob) => ask((host) => host.shot(blob)),
  sha1: (blob) => ask((host) => host.sha1(blob))
};
