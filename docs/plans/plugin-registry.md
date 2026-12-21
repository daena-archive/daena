# Plugin registry remainder

The registry design is in [`PLUGIN_REGISTRY.md`](../plugins/PLUGIN_REGISTRY.md). Host refresh, catalog install, and `daena-plugin keygen` / `sign` already live in this repository.

The [Extensions roadmap](extensions.md#e4--publish-a-useful-github-registry)
tracks release discovery, ranking and desktop acceptance. The remaining
operations checks belong in the registry repository.

1. Verify that `main` requires review and prevents force pushes.
2. Pages serves both snapshots. Verify that a merged registration reaches
   the published trust snapshot and that the scheduled release workflow
   publishes eligible signed assets. An empty catalog remains valid when
   no eligible releases exist.
