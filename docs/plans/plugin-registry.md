# Registry operations and rollout

The registry design is in [`PLUGIN_REGISTRY.md`](../plugins/PLUGIN_REGISTRY.md). Host refresh, catalog install, and `daena-plugin keygen` / `sign` already live in this repository.

The [Extensions roadmap](extensions.md#e4--publish-a-useful-github-registry)
tracks release discovery, ranking and desktop acceptance. The remaining
operations checks belong in the registry repository.

The [registration PR](https://github.com/daena-archive/plugin-registry/pull/1)
passed the read-only [compiler checks](../plugins/PLUGIN_REGISTRY.md#registry-repository-layout).
The [post-merge deployment](https://github.com/daena-archive/plugin-registry/actions/runs/50833065891)
published the registered key in [trust.json](https://daena-archive.github.io/plugin-registry/trust.json)
and replaced the empty [catalog](https://daena-archive.github.io/plugin-registry/catalog.json)
with a verified signed release. A [manual refresh](https://github.com/daena-archive/plugin-registry/actions/runs/50833709622)
restored the asset cache and published the next version with its exact tag,
digest and [metadata](https://daena-archive.github.io/plugin-registry/catalog-metadata.json).
A [repeat refresh](https://github.com/daena-archive/plugin-registry/actions/runs/50835894160)
reported seven downloads, matching four for 1.0.0 and three for 1.1.0 at
observation time. Those counters include verification and test downloads.

## E7 operations

The [active GitHub ruleset](https://github.com/daena-archive/plugin-registry/rules/30136623)
targets `main` with no bypass actors. One independent approval and an
up-to-date GitHub Actions `validate` check are required. New commits dismiss
stale approvals. Force pushes and deletion are blocked. The Pages
environment accepts only `main`. Run `npm run check:operations` from the
registry checkout with GitHub CLI administration visibility to recheck
the effective policy. Keep [ownership verification](../plugins/PLUGIN_REGISTRY.md#identity-proof)
in review. With one maintainer, a second eligible reviewer is needed for
the maintainer’s own PRs.

### Outage and recovery

An isolated GitHub Pages deployment and a macOS Tauri test profile
exercised this sequence with a synthetic publisher. Repeat it in a
disposable repository when changing publication or the desktop refresh
path. Keep the production index and signing keys out of the drill.

1. Publish signed 1.0.0, refresh and verify its download reaches review.
2. Revoke that digest, simulate HTTP 503 for release discovery and leave
   partial files in the collector output. The workflow deployed the
   separately staged trust file and reported the discovery failure.
   Daena retained the previous listing and save time. The same download
   failed with `package digest is revoked`.
3. Restore the feed with a signed 1.1.0, retaining the revocation. The
   collector reused the cached asset, excluded it as revoked and fetched
   the replacement. The next refresh showed a fresh catalog and the
   replacement reached registered-publisher review.

### Remaining checks

- Observe a production `schedule` event. Verify the deployment and cache
  restore, compare eligible cumulative GitHub counters to the published
  metadata at observation time, and confirm no registration change.
  Manual deployments and the disposable rehearsal do not close this check.
- Land the independently staged trust artifact, cache statistics, policy
  audit and review checklist through the protected registry PR process.
  Verify the effective settings and the first deployment after merge.
