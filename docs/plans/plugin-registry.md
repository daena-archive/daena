# Plugin registry remainder

The registry design is in [`PLUGIN_REGISTRY.md`](../plugins/PLUGIN_REGISTRY.md). Host refresh, catalog install, and `daena-plugin keygen` / `sign` already live in this repository.

The [Extensions roadmap](extensions.md#e4--publish-a-useful-github-registry)
tracks release discovery, ranking and desktop acceptance. The remaining
operations checks belong in the registry repository.

1. Verify that `main` requires review and prevents force pushes.
2. Verify that PR validation runs the [compiler tests](../plugins/PLUGIN_REGISTRY.md#registry-repository-layout)
   with read-only access. Confirm a reviewed merge updates the keys and
   revocations in [trust.json](https://daena-archive.github.io/plugin-registry/trust.json).
3. Check the scheduled, manual and post-merge Pages deployments. Verify
   an empty [catalog.json](https://daena-archive.github.io/plugin-registry/catalog.json)
   with no eligible releases, then a signed release with the correct tag,
   digest and [metadata](https://daena-archive.github.io/plugin-registry/catalog-metadata.json).
   Check that a repeat refresh reuses the asset cache and recalculates counts.
4. In a disposable deployment, simulate a discovery outage and confirm Pages
   still publishes updated revocations. The desktop should keep the previous
   listings and reject a newly revoked download. Restore the feed and verify
   the next successful refresh.
