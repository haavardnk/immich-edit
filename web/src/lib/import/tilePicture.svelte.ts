import { importModule } from '#lib/import/module.svelte.ts';
import { pictures } from '#lib/import/pictures.ts';
import type { ImportItem } from '#lib/import/shots.ts';

export interface TilePicture {
  readonly src: string | null;
  readonly missing: boolean;
}

export function tilePicture(item: () => ImportItem | null): TilePicture {
  const file = $derived(item()?.look.file);
  let made = $state.raw<{ file: File; src: string | null } | null>(null);
  const src = $derived.by(() => {
    const now = item();
    if (!now) return null;
    return made && made.file === file ? made.src : pictures.held(now);
  });

  $effect(() => {
    const now = item();
    const wanted = file;
    if (!now || !wanted || importModule.scan?.removed) return;
    let mounted = true;
    void pictures
      .tile(now, () => mounted)
      .then((found) => {
        if (mounted) made = { file: wanted, src: found };
      });
    return () => {
      mounted = false;
    };
  });

  return {
    get src() {
      return src;
    },
    get missing() {
      return made !== null && made.file === file && made.src === null;
    }
  };
}
