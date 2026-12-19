# Architecture

```text
uiicons.json
    │
    ▼
providers.rs  ── path templates, licenses, file aliases
    │
    ├─ update.rs ── explicit HTTP (raw GitHub + jsDelivr). Not used by build.
    │       │
    │       ▼
    │   .uiicons/cache
    │
    ▼
assemble.rs ── read cache only
    │
    ▼
IconPackBuilder ── dedupe bytes, explicit then automatic aliases
    │
    ▼
EmbeddedIcons ── HashMap<name, blob index> + Vec<SVG>
    │
    ├─ uiicons.bin  (build script, include_bytes!)
    └─ optional export directory (only when opted in; not created by default)
```

## Why the old build cloned repositories

`build()` used to call `git ls-remote` and then download a full repository zip on every config change. That depended on GitHub being reachable, pulled in `git2`, and walked the extracted tree with `ends_with`, which also matched the wrong file (`xhome.svg` matched `home.svg`). A missing icon was skipped. `load` panicked on a bad blob. `find` and `par_find` scanned a `HashMap` that `get` already indexed. `unsafe impl Send/Sync` was unnecessary. Several provider templates did not match upstream.

The replacement keeps the same job — turn a JSON selection into servable SVG bytes — and splits "fetch" from "compile".

## Runtime

`EmbeddedIcons` owns `Vec<Vec<u8>>` of unique documents and a sorted name table. Lookup normalizes the key and probes a `HashMap`. Ambiguous names are real entries so `try_get` can explain them; their blob index is unused.

`Send` and `Sync` come from the owned data. There is no `unsafe`.

`get` returns `Option<&[u8]>`. Callers that only need to write the body to a socket do not clone. Callers that need an owned buffer call `.to_vec()`.

## Build feature

Optional dependencies: `serde`, `serde_json`, `schemars`, `reqwest` (blocking, rustls). Removed: `rayon`, `git2`, `jwalk`, `zip`, `blake3`.

`reqwest` is compiled only into the update path. A unit test reads the build-module sources and fails if they mention `reqwest` or `github.com`.

## Extension points

- New provider: data in `src/providers.rs`. See `docs/PROVIDERS.md`.
- New alias: `aliases` in JSON, per-icon `aliases`, provider `file_aliases`, or Lucide sidecar JSON discovered at update time.
- Icons that are not from a provider: `IconPackBuilder` with your own bytes.

## Limitations

- Upstream filenames are case-sensitive. `Buildings/home-line` is not `buildings/home-line`.
- Only Lucide publishes a sidecar this crate knows how to read. Other synonyms are either a built-in file alias or your config.
- Static export writes one file per safe name, so the web server can address them. That duplicates bytes on disk. The binary pack does not. The export directory is never created unless `export.directory` or `build!(export = "...")` sets it.
- Qualified names are not exported as files.
- The embedded binary format can change without a crate version bump while the line is 0.1.x. It is an `OUT_DIR` artifact, not a stable interchange format.
- Remix Icon and thesvg have license terms that are stricter than MIT when the icons are republished as a collection. The crate does not do that; your distribution might. Read `LICENSES.md`.
