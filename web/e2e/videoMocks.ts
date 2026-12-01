import { readFileSync } from 'node:fs';
import type { Page, Route } from '@playwright/test';

const CLIP = readFileSync(new URL('./fixtures/clip.webm', import.meta.url));

export type VideoStream = { requests: string[]; broken: boolean };

function slice(route: Route, range: string | undefined) {
  const size = CLIP.length;
  const match = range ? /bytes=(\d*)-(\d*)/.exec(range) : null;
  if (!match) {
    return route.fulfill({
      status: 200,
      contentType: 'video/webm',
      headers: { 'Accept-Ranges': 'bytes' },
      body: CLIP
    });
  }
  const start = match[1] ? Number(match[1]) : size - Number(match[2]);
  const end = match[1] && match[2] ? Math.min(Number(match[2]), size - 1) : size - 1;
  if (start >= size || start > end) {
    return route.fulfill({ status: 416, headers: { 'Content-Range': `bytes */${size}` } });
  }
  return route.fulfill({
    status: 206,
    contentType: 'video/webm',
    headers: {
      'Accept-Ranges': 'bytes',
      'Content-Range': `bytes ${start}-${end}/${size}`
    },
    body: CLIP.subarray(start, end + 1)
  });
}

export async function mockVideoStream(page: Page): Promise<VideoStream> {
  const stream: VideoStream = { requests: [], broken: false };
  await page.route('**/api/assets/*/video', (route) => {
    stream.requests.push(new URL(route.request().url()).pathname);
    if (stream.broken) {
      return route.fulfill({ status: 200, contentType: 'video/webm', body: 'not a video' });
    }
    return slice(route, route.request().headers()['range']);
  });
  return stream;
}
