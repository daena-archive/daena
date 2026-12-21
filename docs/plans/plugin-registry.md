# Plugin registry remainder

The registry design is in [`PLUGIN_REGISTRY.md`](../plugins/PLUGIN_REGISTRY.md). Host refresh, catalog install, and `daena-plugin keygen` / `sign` already live in this repository.

The [Extensions roadmap](extensions.md#e4--publish-a-useful-github-registry)
tracks release discovery, ranking and desktop acceptance. The remaining
operations checks belong in the registry repository.

1. Verify that `main` requires review and prevents force pushes.
2. Verify that validation and publication run the [compiler tests](../plugins/PLUGIN_REGISTRY.md#registry-repository-layout)
   and that a merged registration reaches the Pages trust snapshot. Check
   the catalog separately. The current compiler emits an empty list.
3. Once E4 adds scheduled discovery, verify publication of eligible signed
   assets and an empty catalog when no release qualifies.
