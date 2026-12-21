# Plugin registry remainder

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

1. Protect `main`. At the E5 check GitHub reported an unprotected branch
   with no applicable branch rules. Require review and validation and
   prevent force pushes. Verify the effective rules on the branch.
2. Observe a scheduled run. Check that the new snapshot reuses verified
   assets and matches cumulative GitHub counts without another registration.
3. In a disposable deployment, simulate a discovery outage and confirm Pages
   still publishes updated revocations. The desktop should keep the previous
   listings and reject a newly revoked download. Restore the feed and verify
   the next successful refresh.
