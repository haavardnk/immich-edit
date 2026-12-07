import type { LensProfileMatch, ProfileLensEdits } from '#lib/api/lensProfile.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { neutralEdits } from '#lib/types/edits.ts';
import { beforeEach, describe, expect, it, vi, type MockInstance } from 'vitest';
import { LensProfiles, type LensProfilesCtx } from './lensProfiles.svelte.ts';

const mocks = vi.hoisted(() => ({
  getLensProfile: vi.fn(),
  getLensProfiles: vi.fn()
}));

vi.mock('#lib/api/lensProfile.ts', () => ({
  getLensProfile: mocks.getLensProfile,
  getLensProfiles: mocks.getLensProfiles
}));

function coefficients(k1: number, ca = 0): ProfileLensEdits {
  return {
    k1,
    k2: 0,
    k3: 0,
    vk1: -0.3,
    vk2: 0,
    vk3: 0,
    ca_red_scale_x10000: ca,
    ca_blue_scale_x10000: -ca
  };
}

function match(lens: string, k1: number, picked: boolean): LensProfileMatch {
  return {
    matched: true,
    picked,
    lens,
    focal_length: 50,
    aperture: 2.8,
    edits: coefficients(k1, 4),
    auto: true
  };
}

const AUTO = match('Sony FE 50mm f/1.8', 0.01, false);
const SIGMA = 'Sigma 24-70mm F2.8 DG DN | Art';

function setup(): {
  ctx: LensProfilesCtx;
  profiles: LensProfiles;
  commit: ReturnType<typeof vi.fn>;
} {
  const commit = vi.fn(() => Promise.resolve());
  const ctx: LensProfilesCtx = { assetId: 'a1', edits: neutralEdits(), onCommit: commit };
  return { ctx, profiles: new LensProfiles(ctx), commit };
}

describe('LensProfiles', () => {
  let push: MockInstance<typeof toasts.push>;

  beforeEach(() => {
    mocks.getLensProfile.mockReset();
    mocks.getLensProfiles.mockReset();
    push = vi.spyOn(toasts, 'push').mockImplementation(() => undefined);
  });

  it('picks a lens, enables corrections and loads its coefficients', async () => {
    const { ctx, profiles, commit } = setup();
    mocks.getLensProfile.mockResolvedValue(match(SIGMA, -0.05, true));
    ctx.edits.lens.distortion_amount = 0;
    await profiles.pick(SIGMA);
    expect(mocks.getLensProfile).toHaveBeenCalledWith('a1', SIGMA);
    expect(ctx.edits.lens).toMatchObject({
      profile_lens: SIGMA,
      profile_enabled: true,
      distortion_amount: 100,
      k1: -0.05,
      vk1: -0.3,
      ca_red_scale_x10000: 4
    });
    expect(profiles.active?.lens).toBe(SIGMA);
    expect(commit).toHaveBeenCalledWith('Lens Profile');
  });

  it('returns to the automatic match and lets the server resolve it', async () => {
    const { ctx, profiles, commit } = setup();
    profiles.auto = AUTO;
    Object.assign(ctx.edits.lens, { profile_lens: SIGMA, profile_enabled: true, k1: -0.05 });
    await profiles.pick(null);
    expect(ctx.edits.lens).toMatchObject({
      profile_lens: null,
      profile_enabled: null,
      k1: 0,
      vk1: 0,
      ca_red_scale_x10000: 0
    });
    expect(mocks.getLensProfile).not.toHaveBeenCalled();
    expect(commit).toHaveBeenCalledWith('Lens Profile');
  });

  it('leaves the edits alone when the pick does not fit the camera', async () => {
    const { ctx, profiles, commit } = setup();
    mocks.getLensProfile.mockResolvedValue({ ...AUTO, picked: false });
    await profiles.pick(SIGMA);
    expect(ctx.edits.lens.profile_lens).toBeNull();
    expect(commit).not.toHaveBeenCalled();
    expect(push).toHaveBeenCalledWith('error', `No ${SIGMA} profile fits this camera.`);
  });

  it('drops a pick that resolves after another photo opened', async () => {
    const { ctx, profiles, commit } = setup();
    let resolve: (value: LensProfileMatch) => void = () => undefined;
    mocks.getLensProfile.mockReturnValue(new Promise((r) => (resolve = r)));
    const picking = profiles.pick(SIGMA);
    ctx.assetId = 'a2';
    resolve(match(SIGMA, -0.05, true));
    await picking;
    expect(ctx.edits.lens.profile_lens).toBeNull();
    expect(commit).not.toHaveBeenCalled();
  });

  it('fetches a restored pick once and serves it as the active profile', async () => {
    const { ctx, profiles } = setup();
    profiles.auto = AUTO;
    mocks.getLensProfile.mockResolvedValue(match(SIGMA, -0.05, true));
    ctx.edits.lens.profile_lens = SIGMA;
    profiles.syncPick();
    profiles.syncPick();
    await vi.waitFor(() => expect(profiles.active?.lens).toBe(SIGMA));
    expect(mocks.getLensProfile).toHaveBeenCalledTimes(1);
    ctx.edits.lens.profile_lens = null;
    expect(profiles.active).toBe(AUTO);
  });

  it('keeps a loaded pick when the automatic match reloads', async () => {
    const { profiles } = setup();
    mocks.getLensProfile.mockResolvedValue(match(SIGMA, -0.05, true));
    await profiles.ensurePick('a1', SIGMA);
    mocks.getLensProfile.mockResolvedValue(AUTO);
    profiles.load('a1');
    await vi.waitFor(() => expect(profiles.auto).toBe(AUTO));
    await profiles.ensurePick('a1', SIGMA);
    expect(mocks.getLensProfile).toHaveBeenCalledTimes(2);
  });

  it('loads choices once per photo and retries after a failure', async () => {
    const { ctx, profiles } = setup();
    mocks.getLensProfiles.mockRejectedValueOnce(new Error('offline'));
    profiles.loadChoices();
    await vi.waitFor(() => expect(profiles.choices).toEqual([]));
    expect(push).toHaveBeenCalledWith('error', 'Lens profiles failed to load: offline');
    const choices = [{ name: SIGMA, maker: 'Sigma', adapted: false }];
    mocks.getLensProfiles.mockResolvedValue(choices);
    profiles.loadChoices();
    profiles.loadChoices();
    await vi.waitFor(() => expect(profiles.choices).toEqual(choices));
    expect(mocks.getLensProfiles).toHaveBeenCalledTimes(2);
    ctx.assetId = 'a2';
    profiles.reset();
    expect(profiles.choices).toBeNull();
  });
});

describe('LensProfiles refit', () => {
  beforeEach(() => {
    mocks.getLensProfile.mockReset();
  });

  it("keeps a lens pick that fits this photo with this photo's coefficients", async () => {
    mocks.getLensProfile.mockResolvedValue(match(SIGMA, 0.07, true));
    const { profiles } = setup();
    const lens = { ...neutralEdits().lens, profile_lens: SIGMA, k1: 0.5 };
    const fitted = await profiles.refit(lens);
    expect(mocks.getLensProfile).toHaveBeenCalledWith('a1', SIGMA);
    expect(fitted.profile_lens).toBe(SIGMA);
    expect(fitted.k1).toBe(0.07);
  });

  it("drops a pick that does not fit and takes this photo's automatic profile", async () => {
    mocks.getLensProfile.mockResolvedValue(AUTO);
    const { profiles } = setup();
    const lens = { ...neutralEdits().lens, profile_lens: SIGMA, k1: 0.5 };
    const fitted = await profiles.refit(lens);
    expect(fitted.profile_lens).toBeNull();
    expect(fitted.k1).toBe(0.01);
    expect(fitted.ca_red_scale_x10000).toBe(4);
  });
});
