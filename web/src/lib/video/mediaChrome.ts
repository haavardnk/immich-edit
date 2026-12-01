let loading: Promise<void> | null = null;

export function loadMediaChrome(): Promise<void> {
  loading ??= Promise.all([
    import('media-chrome/media-controller'),
    import('media-chrome/media-control-bar'),
    import('media-chrome/media-play-button'),
    import('media-chrome/media-mute-button'),
    import('media-chrome/media-volume-range'),
    import('media-chrome/media-time-display'),
    import('media-chrome/media-time-range'),
    import('media-chrome/media-fullscreen-button')
  ]).then(
    () => undefined,
    (error: unknown) => {
      loading = null;
      throw error;
    }
  );
  return loading;
}
