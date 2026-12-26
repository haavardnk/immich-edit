import { serveCalls } from '#lib/utils/workerHost.ts';
import { checksum } from './checksum.ts';
import type { ReaderCall } from './host.ts';
import { readShot } from './readShot.ts';
import { blobSource } from './source.ts';

serveCalls<ReaderCall>(async ({ op, blob }) => ({
  value: await (op === 'shot' ? readShot(blobSource(blob)) : checksum(blob)),
  transfer: []
}));
