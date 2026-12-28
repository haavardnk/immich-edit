const DAY_MS = 86_400_000;

function dayOf(time: Date): number {
  return Date.UTC(time.getFullYear(), time.getMonth(), time.getDate());
}

export function dayText(iso: string, now: Date = new Date()): string {
  const time = new Date(iso);
  const days = Math.round((dayOf(now) - dayOf(time)) / DAY_MS);
  if (days === 0) return 'today';
  if (days === 1) return 'yesterday';
  return time.toLocaleDateString('en-GB', {
    day: 'numeric',
    month: 'long',
    year: time.getFullYear() === now.getFullYear() ? undefined : 'numeric'
  });
}

export function momentText(iso: string, now: Date = new Date()): string {
  const time = new Date(iso).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  return `${dayText(iso, now)} at ${time}`;
}
