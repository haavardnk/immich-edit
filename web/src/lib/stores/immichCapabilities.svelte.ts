import { getImmichCapabilities } from '#lib/api/immich.ts';

class ImmichCapabilitiesStore {
  structuredSearch = $state(false);
  structuredSmart = $state(false);
  albumPin = $state(false);
  tagRename = $state(false);
  smartSearch = $state(true);
  ocr = $state(true);
  trash = $state(false);
  trashDays = $state<number | null>(null);
  externalHost = $state<string | null>(null);
  version = $state<string | null>(null);

  load = async (): Promise<void> => {
    try {
      const capabilities = await getImmichCapabilities();
      this.structuredSearch = capabilities.structured_search;
      this.structuredSmart = capabilities.structured_smart;
      this.albumPin = capabilities.album_pin;
      this.tagRename = capabilities.tag_rename;
      this.smartSearch = capabilities.smart_search;
      this.ocr = capabilities.ocr;
      this.trash = capabilities.trash;
      this.trashDays = capabilities.trash_days;
      this.externalHost = capabilities.external_host;
      this.version = capabilities.immich_version;
    } catch {
      this.structuredSearch = false;
      this.structuredSmart = false;
      this.albumPin = false;
      this.tagRename = false;
    }
  };
}

export const immichCapabilities = new ImmichCapabilitiesStore();
