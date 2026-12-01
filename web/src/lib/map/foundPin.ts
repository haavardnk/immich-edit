import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
import { placePin } from '#lib/map/pin.ts';
import { cssToken, tokenMs } from '#lib/motion/tokens.ts';
import type { Map as MapLibreMap, Marker } from 'maplibre-gl';
import { prefersReducedMotion } from 'svelte/motion';

type MapLibre = typeof import('maplibre-gl');

const DROP_PX = 24;

export function dropFoundPin(
  lib: MapLibre,
  map: MapLibreMap,
  at: GeoPoint,
  name: string,
  onOpen: () => void
): Marker {
  const marker = placePin(lib, map, at);
  const element = marker.getElement();
  element.dataset['foundPin'] = '';
  element.setAttribute('role', 'button');
  element.setAttribute('aria-label', name);
  element.tabIndex = 0;
  element.classList.add(
    'cursor-pointer',
    'rounded-full',
    'outline-none',
    'focus-visible:outline-2',
    'focus-visible:outline-offset-2',
    'focus-visible:outline-primary'
  );
  element.addEventListener('click', (event) => {
    event.stopPropagation();
    onOpen();
  });
  element.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    onOpen();
  });
  if (!prefersReducedMotion.current) {
    element.firstElementChild?.animate(
      [
        { transform: `translateY(-${DROP_PX}px)`, opacity: 0 },
        { transform: 'none', opacity: 1 }
      ],
      { duration: tokenMs('--transition-duration-base'), easing: cssToken('--ease-standard') }
    );
  }
  return marker;
}
