import type { Model } from '#lib/api/models.ts';

const KIND_LABELS: Record<string, string> = {
  subject: 'Subject',
  sky: 'Sky',
  depth: 'Depth',
  semantic: 'Scene classes',
  click: 'Click to select',
  parts: 'Face and body',
  denoise: 'AI Denoise'
};

const KIND_DESCRIPTIONS: Record<string, string> = {
  subject: 'Main subject and background',
  sky: 'The sky on its own',
  depth: 'Near and far by distance',
  semantic: 'People, sky, water, plants, buildings and more by name',
  click: 'Any object you click or box',
  parts: 'Skin, hair, eyes, lips, teeth, hands and clothing, per person',
  denoise: 'Cleaner RAW photos at high ISO'
};

const BADGED_TIERS: readonly string[] = ['recommended', 'optional'];

const GPU_LESS_RUNTIMES: readonly string[] = ['cpu', 'off'];

export function kindLabel(kind: string): string {
  return KIND_LABELS[kind] ?? kind;
}

export function kindDescription(kind: string): string | null {
  return KIND_DESCRIPTIONS[kind] ?? null;
}

export function tierBadge(model: Model): string | null {
  return BADGED_TIERS.includes(model.tier) ? model.tier : null;
}

export function installPercent(m: Model): number {
  if (m.size_bytes <= 0) return 0;
  return Math.min(100, Math.round((m.progress_bytes / m.size_bytes) * 100));
}

export function formatSeconds(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)} s` : `${ms} ms`;
}

export function formatSize(bytes: number): string {
  if (bytes >= 1_000_000_000_000) return `${(bytes / 1_000_000_000_000).toFixed(1)} TB`;
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(1)} GB`;
  return `${Math.round(bytes / 1_000_000)} MB`;
}

export function modelDetail(model: Model): string {
  const costs = [`~${formatSeconds(model.gpu_ms)} GPU`];
  if (model.cpu_ms > 0 && !model.gpu_only) costs.push(`~${formatSeconds(model.cpu_ms)} CPU`);
  const tile = model.kind === 'denoise' ? ` per ${model.input_edge} px tile` : '';
  return [
    formatSize(model.size_bytes),
    `${formatSize(model.gpu_mb * 1_000_000)} VRAM`,
    `${costs.join(' · ')}${tile}`,
    model.license
  ].join(' · ');
}

export function needsGpu(model: Model, runtime: string): boolean {
  return model.gpu_only && GPU_LESS_RUNTIMES.includes(runtime);
}

export function needsLicence(model: Model): boolean {
  return model.requires_acceptance && !model.installed && !model.installing;
}

export function recommendedDownloads(models: readonly Model[], runtime: string): Model[] {
  return models.filter(
    (m) =>
      m.tier === 'recommended' &&
      !m.installed &&
      !m.installing &&
      !m.requires_acceptance &&
      !needsGpu(m, runtime)
  );
}

export function licenceTitle(model: Model): string {
  return `Download ${model.name}?`;
}

export function licenceSummary(model: Model): string {
  const size = formatSize(model.size_bytes);
  const files = model.file_count > 1 ? `${size} in ${model.file_count} files` : size;
  return model.gpu_only ? `${files} · runs on the GPU only` : files;
}

export function modelActionFailure(model: Model, reason: string): string {
  const action = model.installing
    ? `cancel the ${model.name} download`
    : model.installed
      ? `remove ${model.name}`
      : `download ${model.name}`;
  return `Couldn't ${action}: ${reason}`;
}
