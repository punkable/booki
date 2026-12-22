/** How many versions stay public, the current one included. */
const PUBLIC_VERSIONS = 3;

const parts = (tag) => /^v(\d+)\.(\d+)\.(\d+)$/.exec(tag)?.slice(1).map(Number);
const newer = (a, b) => b[0] - a[0] || b[1] - a[1] || b[2] - a[2];

/** Which releases must change so only the newest few up to `current` are
 *  public: `[{ id, draft }]`. Releases newer than `current`, prereleases and
 *  tags that are not versions are left alone. */
export function releaseVisibility(releases, current) {
  const now = parts(current);
  if (!now) throw new Error(`Not a version tag: ${current}`);
  return releases
    .map((release) => ({ ...release, version: parts(release.tag_name) }))
    .filter((release) => release.version && !release.prerelease && newer(release.version, now) >= 0)
    .sort((a, b) => newer(a.version, b.version))
    .map((release, index) => ({ id: release.id, draft: index >= PUBLIC_VERSIONS, was: release.draft }))
    .filter(({ draft, was }) => draft !== was)
    .map(({ id, draft }) => ({ id, draft }));
}
