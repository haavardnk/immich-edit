import init, { WebRenderer, render_inputs } from '#lib/wasm/web_render.js';
import { serveCalls } from '#lib/utils/workerHost.ts';
import { createDispatcher } from './dispatch';

serveCalls(
  createDispatcher(async () => {
    await init();
    return { renderer: await WebRenderer.create(), inputs: render_inputs };
  })
);
