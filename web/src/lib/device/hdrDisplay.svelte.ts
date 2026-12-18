import { MediaQuery } from 'svelte/reactivity';
import { showsGainMaps } from '#lib/device/gainMapBrowser.ts';

type BrandedNavigator = Navigator & { userAgentData?: { brands?: { brand: string }[] } };

function browserShowsGainMaps(): boolean {
  if (typeof navigator === 'undefined') return false;
  const brands = (navigator as BrandedNavigator).userAgentData?.brands ?? [];
  return showsGainMaps(
    brands.map(({ brand }) => brand),
    navigator.userAgent,
    navigator.maxTouchPoints
  );
}

function limitsRange(): boolean {
  return typeof CSS !== 'undefined' && CSS.supports('dynamic-range-limit', 'constrained');
}

class HdrDisplay {
  readonly #screen = new MediaQuery('dynamic-range: high', false);
  readonly browser = browserShowsGainMaps();
  readonly limits = limitsRange();

  get screen(): boolean {
    return this.#screen.current;
  }

  get shows(): boolean {
    return this.screen && this.browser;
  }

  get grid(): boolean {
    return this.shows && this.limits;
  }
}

export const hdrDisplay = new HdrDisplay();
