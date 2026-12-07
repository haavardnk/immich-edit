import type {
  MaskKind,
  MaskPart,
  PartGroup,
  SemanticClass,
  SemanticGroup
} from '#lib/api/masks.ts';
import { listModels, type ModelKind } from '#lib/api/models.ts';
import { groupParts, visibleSceneGroups } from '#lib/types/masks.ts';

const MASK_KINDS: readonly string[] = [
  'subject',
  'sky',
  'depth',
  'semantic',
  'click'
] satisfies MaskKind[];

function isMaskKind(kind: ModelKind): kind is MaskKind {
  return MASK_KINDS.includes(kind);
}

class MaskModelsState {
  kinds = $state<{ kind: MaskKind; installed: boolean }[]>([]);
  semanticClasses = $state<SemanticClass[]>([]);
  semanticGroups = $state<SemanticGroup[]>([]);
  classNames = $derived(new Map(this.semanticClasses.map((c) => [c.id, c.name])));
  sceneGroups = $derived(visibleSceneGroups(this.semanticGroups, this.semanticClasses, this.kinds));
  peopleMasks = $state(false);
  parts = $state<MaskPart[]>([]);
  partGroups = $state<PartGroup[]>([]);
  partsMasks = $state(false);
  partsAvailable = $state(false);
  partNames = $derived(new Map(this.parts.map((p) => [p.id, p.name])));
  names = $derived({ classes: this.classNames, parts: this.partNames });
  personParts = $derived(this.partsMasks ? groupParts(this.partGroups, this.parts) : []);
  peopleAccess = $derived({ people: this.peopleMasks, parts: this.personParts.length > 0 });
  enabled = $state(false);
  partsOffered = $derived(this.enabled && this.partsAvailable && !this.partsMasks);
  failed = $state(false);

  get unavailable(): string | null {
    if (this.failed) return 'Could not reach the server to check for AI models.';
    if (!this.enabled)
      return 'AI masks are turned off on this server. An administrator can enable the segmentation runtime.';
    if (this.kinds.length === 0) return 'No AI mask models are available on this server.';
    return null;
  }

  installed(kind: MaskKind): boolean {
    return this.kinds.some((entry) => entry.kind === kind && entry.installed);
  }

  load = async (): Promise<void> => {
    try {
      const models = await listModels();
      this.failed = false;
      this.enabled = models.enabled;
      this.semanticClasses = models.semantic_classes ?? [];
      this.semanticGroups = models.semantic_groups ?? [];
      this.peopleMasks = models.enabled && models.people_masks === true;
      this.parts = models.parts ?? [];
      this.partGroups = models.part_groups ?? [];
      this.partsMasks = models.enabled && models.parts_masks === true;
      this.partsAvailable = models.parts_available === true;
      this.kinds = models.enabled
        ? [...new Set(models.models.map((m) => m.kind).filter(isMaskKind))].map((kind) => ({
            kind,
            installed: models.models.some((m) => m.kind === kind && m.installed)
          }))
        : [];
    } catch {
      this.failed = true;
      this.enabled = false;
      this.kinds = [];
      this.semanticClasses = [];
      this.semanticGroups = [];
      this.peopleMasks = false;
      this.parts = [];
      this.partGroups = [];
      this.partsMasks = false;
      this.partsAvailable = false;
    }
  };
}

export const maskModels = new MaskModelsState();
