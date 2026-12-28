import { createHost } from '#lib/commands/host.ts';
import type { Point } from '#lib/gestures/point.ts';

export const gridAnchor = createHost<(at: Point | null) => () => void>();
