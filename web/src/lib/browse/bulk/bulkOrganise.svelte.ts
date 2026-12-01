import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
import type { BulkMenuAction } from '#lib/browse/bulk/bulkMenu.ts';
import { multiDetail } from '#lib/browse/bulk/bulkRules.ts';
import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
import type { Capability } from '#lib/browse/capabilities.ts';
import { SURVEY_MIN, type MultiMode } from '#lib/browse/compareEntry.ts';
import { editableViewedAlbum } from '#lib/browse/viewedAlbum.ts';
import { layout } from '#lib/device/layout.svelte.ts';
import type { KeybindId } from '#lib/shortcuts/table.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { compare as compareStore } from '#lib/stores/compare.svelte.ts';
import {
  mdiCompare,
  mdiEyeOutline,
  mdiGrid,
  mdiImageAlbum,
  mdiMinusBoxOutline,
  mdiTagOutline
} from '@mdi/js';

export type BulkPicker = 'albums' | 'tags';

export interface BulkPickerRow {
  picker: BulkPicker;
  label: string;
  title: string;
  icon: string;
  needs: Capability | null;
  disabled: boolean;
}

export interface BulkRemoveAction extends BulkMenuAction {
  albumName: string;
}

export interface BulkMultiAction extends BulkMenuAction {
  bind: KeybindId;
}

class BulkOrganise {
  readonly #blocked = $derived(bulkScope.count === 0 || bulkActions.metaBusy);

  readonly albums: BulkPickerRow = $derived({
    picker: 'albums',
    label: 'Albums…',
    title: 'Albums',
    icon: mdiImageAlbum,
    needs: null,
    disabled: this.#blocked
  });

  readonly tags: BulkPickerRow = $derived({
    picker: 'tags',
    label: 'Tags…',
    title: 'Tags',
    icon: mdiTagOutline,
    needs: 'metadata',
    disabled: this.#blocked
  });

  readonly remove: BulkRemoveAction | null = $derived.by(() => {
    const album = editableViewedAlbum();
    if (!album) return null;
    return {
      label: `Remove from ${album.albumName}`,
      icon: mdiMinusBoxOutline,
      bind: null,
      detail: null,
      albumName: album.albumName,
      disabled: this.#blocked,
      run: () => void bulkActions.removeFromAlbum(album)
    };
  });

  readonly multi: BulkMultiAction = $derived(
    this.#multi(
      bulkScope.count >= SURVEY_MIN && compareStore.surveyAvailable ? 'survey' : 'compare'
    )
  );

  readonly view: BulkMultiAction | null = $derived.by(() => {
    const id = bulkScope.single?.id;
    if (!id) return null;
    return {
      label: 'View',
      icon: mdiEyeOutline,
      bind: 'openLoupe',
      detail: null,
      disabled: false,
      run: () => browseView.openLoupe(id)
    };
  });

  readonly editShown = $derived(!layout.phone);

  #multi(mode: MultiMode): BulkMultiAction {
    return {
      label: mode === 'compare' ? 'Compare' : 'Survey',
      icon: mode === 'compare' ? mdiCompare : mdiGrid,
      bind: mode === 'compare' ? 'enterCompare' : 'enterSurvey',
      detail: multiDetail(mode, bulkScope.count, compareStore.paneLimit),
      disabled: bulkScope.count < 2 || bulkScope.selectingAll,
      run: () => bulkActions.multi(mode)
    };
  }
}

export const bulkOrganise = new BulkOrganise();
