import { libraryStatus, missingGroup, mountFolders } from '#lib/settings/libraryStatus.ts';
import { describe, expect, it } from 'vitest';

describe('libraryStatus', () => {
  it('names the free space of a ready folder', () => {
    expect(libraryStatus({ status: 'ready', free: 1_812_000_000_000 })).toMatchObject({
      label: 'Ready · 1.8 TB free',
      color: 'success'
    });
  });
});

describe('missingGroup', () => {
  it('is the group of the folder when immich-edit is not in it', () => {
    expect(missingGroup('1000:1000', '10001:10001')).toBe('1000');
  });

  it('is nothing when the group matches or is unknown', () => {
    expect(missingGroup('1000:10001', '10001:10001')).toBeNull();
    expect(missingGroup(null, '10001:10001')).toBeNull();
  });
});

describe('mountFolders', () => {
  it('is the folder itself for one library', () => {
    expect(mountFolders(['/external/videos/DJI'])).toEqual(['/external/videos/DJI']);
  });

  it('is the closest folder that holds the libraries', () => {
    expect(mountFolders(['/external/lib1', '/external/lib10', '/external/lib2/old'])).toEqual([
      '/external'
    ]);
    expect(mountFolders(['/mnt/user/photos/', '/mnt/user/photos/2025'])).toEqual([
      '/mnt/user/photos'
    ]);
  });

  it('keeps folders apart that share nothing', () => {
    expect(mountFolders(['/external/a', '/photos', '/external/b'])).toEqual([
      '/external',
      '/photos'
    ]);
  });
});
