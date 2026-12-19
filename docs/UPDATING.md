# Updating and offline builds

## What a normal build does

`uiicons::build()` runs inside your `build.rs`. It:

1. Tells Cargo to rerun when `uiicons.json`, the cache directory, `UIICONS_CACHE_DIR`, or `UIICONS_CONFIG` changes.
2. Writes `.uiicons/uiicons.schema.json` (next to the cache directory, or next to `UIICONS_CACHE_DIR`) if the schema bytes changed.
3. Does nothing else when `uiicons.json` is missing or `icons` is empty. No sample config is written.
4. When `icons` lists entries, downloads any selected file that is not cached yet, then deletes cached files the config no longer uses. The cache holds the same icons as `uiicons.json`.
5. Deduplicates SVG bytes, applies alias rules, and writes `OUT_DIR/uiicons/generated/uiicons.bin` if the bytes changed.
6. Exports static files only when asked: `export.directory` in `uiicons.json`, or `uiicons::build!(export = "public/uiicons")` / `BuildOptions.export_directory`. A `component` block does not create `public/`.
7. Sets `UIICONS_BIN` so `uiicons::embedded_icons!()` can `include_bytes!` the pack.

A download uses `raw.githubusercontent.com` and then jsDelivr. It does not call the GitHub REST API. `cargo test` for this crate does not need a token.

Changing `uiicons.json` is enough. The next build adds icons that are new and drops icons that were removed, including their cached SVG and ETag. A complete, unchanged cache does not open a socket. A file that is still missing after a download is a warning, not a failed compile. `uiicons-update --check` still fails when the cache is incomplete, and it never downloads.

## What update does

`uiicons::update()` and the `uiicons-update` binary:

1. Read the same config and cache paths (`UIICONS_CONFIG`, `UIICONS_CACHE_DIR`).
2. For each icon, request just that SVG. Candidate paths are the built-in file alias (Lucide `home` tries `icons/house.svg` first), then the literal name, then any alias already discovered in the cache.
3. Try `https://raw.githubusercontent.com/<owner>/<repo>/<branch>/<path>`, then `https://cdn.jsdelivr.net/gh/<owner>/<repo>@<branch>/<path>`.
4. Retry 408, 425, 429, 500, 502, 503, and 504 with a short backoff. Other errors fail that icon.
5. Send `If-None-Match` when an ETag is stored. HTTP 304 leaves the file in place.
6. Reject bodies that are not SVG, or that exceed 2 MiB.
7. For Lucide, also fetch the sibling `.json` and record alias names under `.uiicons/cache/_meta/aliases/lucide.json`.

Whole repositories are not cloned. Material Design Icons in particular is only the handful of `24px.svg` files you named.

`--force` ignores ETags. `--check` runs the offline resolver and does not construct an HTTP client.

## Cache layout

```text
.uiicons/
  uiicons.schema.json
  cache/
    lucide/icons/house.svg
    lucide/icons/house.json
    google/src/action/home/materialicons/24px.svg
    _meta/etags.json
    _meta/aliases/lucide.json
```

Delete a provider directory to force a fresh download of those files. Delete `_meta/aliases` to drop discovered names; the next update recreates them from the current config only.

## Reproducibility

Given the same config and the same cached bytes, the pack is deterministic: names are stored in sorted order and identical documents share one blob. The embedded format is private (`speedy`); load it with `EmbeddedIcons::try_load` or the macro, not by hand.

Updating moves you onto whatever the upstream branch currently serves. Pin nothing automatically. If you need a frozen set, keep the cache (or commit the packed selection another way) and do not re-run update.

## Using the crate as a library without a build script

`IconPackBuilder` is available with default features. It does not read the cache and it does not link the HTTP client. The `build` feature is only required for `build`, `update`, the JSON config, and `uiicons-update`.
