import { makePng, type PreviewRequest } from './helpers';

const SOURCE = { w: 12000, h: 8000 };

function sourceRender(req: PreviewRequest): Buffer {
  const roi = req.roi ?? [0, 0, 1, 1];
  const w = SOURCE.w * roi[2];
  const h = SOURCE.h * roi[3];
  const scale = Math.min(1, req.max_edge / Math.max(w, h));
  return makePng(Math.max(1, Math.round(w * scale)), Math.max(1, Math.round(h * scale)));
}

export const SOURCE_MOCKS = { previewRender: sourceRender, sourceSize: SOURCE };
