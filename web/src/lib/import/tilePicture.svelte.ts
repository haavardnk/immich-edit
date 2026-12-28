import { importModule } from '#lib/import/module.svelte.ts';
import { pictures } from '#lib/import/pictures.ts';
import type { ImportItem } from '#lib/import/shots.ts';

export interface TilePicture {
  readonly src: string | null;
  readonly missing: boolean;
}

export function tilePicture(item: () => ImportItem): TilePicture {
  const file = $derived(item().look.file);
  let made = $state.raw<{ file: File; src: string | null } | null>(null);
  const src = $derived(made?.file === file ? made.src : pictures.held(item()));

  $effect(() => {
    if (importModule.scan?.removed) return;
    const wanted = file;
    let mounted = true;
    void pictures
      .tile(item(), () => mounted)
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
      return made?.file === file && made.src === null;
    }
  };
}
