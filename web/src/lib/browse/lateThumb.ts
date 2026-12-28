const WAITS_MS = [2_000, 4_000, 8_000, 16_000, 30_000];
export const BLANK_IMAGE =
  'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';

export function lateThumb(image: HTMLImageElement): () => void {
  let wanted = '';
  let tries = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function onerror(): void {
    if (image.src !== wanted) tries = 0;
    wanted = image.src;
    image.src = BLANK_IMAGE;
    clearTimeout(timer);
    const wait = WAITS_MS[tries];
    tries += 1;
    if (wait === undefined) return;
    timer = setTimeout(() => {
      if (image.src === BLANK_IMAGE) image.src = wanted;
    }, wait);
  }

  image.addEventListener('error', onerror);
  return () => {
    clearTimeout(timer);
    image.removeEventListener('error', onerror);
  };
}
