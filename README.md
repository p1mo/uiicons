<div align="center">

# uiicons

**Embed a chosen set of SVG icons in a Rust binary and serve the bytes to a frontend.**

[![Crates.io](https://img.shields.io/crates/v/uiicons?style=for-the-badge)](https://crates.io/crates/uiicons)
[![Documentation](https://img.shields.io/docsrs/uiicons?style=for-the-badge)](https://docs.rs/uiicons)
[![Deps.rs Repository Dependencies](https://img.shields.io/deps-rs/repo/github/p1mo/uiicons?style=for-the-badge)](https://deps.rs/crate/uiicons/latest)
[![License](https://img.shields.io/crates/l/uiicons?style=for-the-badge)](LICENSE_MIT)

</div>

---

## Providers

Canonical ids (dashes, underscores, and case are ignored in config):

| Id | Set | License |
| --- | --- | --- |
| `bootstrap` | Bootstrap Icons | MIT |
| `devicons` | Devicon | MIT |
| `feather` | Feather | MIT |
| `google` | Material Design Icons | Apache-2.0 |
| `heroicons` | Heroicons | MIT |
| `iconoir` | Iconoir | MIT |
| `ionicons` | Ionicons | MIT |
| `lucide` | Lucide | ISC |
| `phosphor` | Phosphor | MIT |
| `radix` | Radix Icons | MIT |
| `remixicon` | Remix Icon | LicenseRef-Remix-Icon-1.0 |
| `simpleicons` | Simple Icons | CC0-1.0 |
| `tabler` | Tabler Icons | MIT |
| `thesvg` | thesvg | MIT OR LicenseRef-thesvg-ui-icons |

Details, kinds, and name shapes are in [docs/PROVIDERS.md](docs/PROVIDERS.md). Attribution is in [LICENSES.md](LICENSES.md).

## Install

```toml
[build-dependencies]
uiicons = { version = "0.1", features = ["build"] }

[dependencies]
uiicons = "0.1"
```

The `build` feature is only needed in `build.rs` and for `uiicons-update`. Application code and `IconPackBuilder` work with the default features.

## Basic usage

`uiicons.json` (you create this; the build does not):

```json
{
  "$schema": ".uiicons/uiicons.schema.json",
  "aliases": { "start": "home" },
  "icons": {
    "home": {
      "source": "lucide",
      "icon": "home",
      "aliases": ["house-home"]
    },
    "shield": {
      "source": "phosphor",
      "icon": "shield",
      "kind": "light"
    },
    "action_123": {
      "source": "google",
      "icon": "action/123",
      "kind": "sharp"
    }
  }
}
```

`build.rs`:

```rust
fn main() {
    // `uiicons::build()` is the same call. Neither creates a `public/` directory.
    if let Err(err) = uiicons::build!() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
```

Application code, after that build script has run:

```rust
fn main() {
    let icons = uiicons::embedded_icons!();
    let svg: Option<&[u8]> = icons.get("home");
    let _ = svg;
}
```

`embedded_icons!` only loads the pack from `UIICONS_BIN`. It does not write files.

`build()` / `build!()` read `uiicons.json` and do not create one. A missing file embeds an empty pack and leaves the cache untouched. The JSON schema is still written next to the cache directory when its bytes change.

If the file lists icons, any SVG that is not cached yet is downloaded from `raw.githubusercontent.com`, then jsDelivr. That path does not use the GitHub REST API. Icons you remove from the file are removed from `.uiicons/cache`, so the cache stays the same set. A cache that already matches is left alone and does not open a socket. If a download fails, Cargo prints a warning and the build still succeeds with whatever is already cached.

A `public/` directory is not created unless you opt in. See [Web component](#web-component).

You can still refresh icons yourself:

```text
uiicons-update
```

or, from Rust, `uiicons::update()?`. Then `cargo build` stays offline when the cache is complete.

## Lookup

```rust
let icons = uiicons::embedded_icons!();

// Canonical key from uiicons.json.
let svg = icons.get("home");

// Explicit alias, global alias, and the upstream file stem.
let svg = icons.get("house-home");
let svg = icons.get("start");
let svg = icons.get("house");

// Provider-qualified names. These stay unique when bare names collide.
let svg = icons.get("lucide:house");
let svg = icons.get("lucide:default:house");
let svg = icons.get("phosphor:light:shield");
let svg = icons.get("google:sharp:action/123");

// Same payload, not a copy.
assert!(std::ptr::eq(icons.get("home").unwrap(), icons.get("lucide:house").unwrap()));

match icons.try_get("home") {
    Ok(bytes) => { let _ = bytes; }
    Err(uiicons::LookupError::NotFound { .. }) => {}
    Err(uiicons::LookupError::Ambiguous { candidates, .. }) => {
        let _ = candidates;
    }
    Err(uiicons::LookupError::EmptyName | uiicons::LookupError::InvalidName { .. }) => {}
}
```

Names are trimmed and lowercased. `Home` and `home` are the same key.

## Aliases

See [docs/ALIASES.md](docs/ALIASES.md). Short version:

1. The JSON key and each entry's `aliases`, plus the top-level `aliases` map, are explicit. Two explicit names that point at different SVGs are a build error.
2. Automatic names fill whatever is left: `provider:key`, `provider:icon`, `provider:kind:icon`, the upstream stem, and known synonyms (`home` → Lucide/Phosphor `house`). They never override an explicit name.
3. If two different SVGs want the same automatic name, that name is ambiguous. `get` returns `None`. `try_get` lists the canonical keys. Use a qualified name.

In-memory packs use the same rules through `IconPackBuilder`, so custom aliases do not need a provider. No `build` feature and no `uiicons.json`:

```rust
use uiicons::{IconPackBuilder, IconSpec};

fn main() -> Result<(), uiicons::PackError> {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#;
    let mut pack = IconPackBuilder::new();
    pack.add(IconSpec {
        key: "home",
        svg,
        provider: "lucide",
        kind: "default",
        icon: "house",
        aliases: &["house-home"],
        auto_aliases: &[],
    })?;
    let icons = pack.finish()?;
    assert!(std::ptr::eq(
        icons.get("home").unwrap(),
        icons.get("lucide:house").unwrap()
    ));
    Ok(())
}
```

## Errors

`build()` and `build!()` return `uiicons::Error`. The display text is the message you want in CI. Prefer printing it, as in the `build.rs` above, instead of `unwrap()` (which shows the debug form).

Hard failures:

- unknown `source`
- Google or Remix icon missing `category/name`
- cached file is empty or not an SVG
- explicit alias collision
- `export` directory is absolute or contains `..`
- custom element name is not a lowercase hyphenated name, or `component` color is not `stroke`, `fill`, or `none`

Not failures:

- `uiicons.json` is missing (empty pack, cache left as it is)
- `icons` is empty
- an SVG is still missing after a download (Cargo warning; `uiicons-update --check` and `uiicons::check` fail)

`try_get` distinguishes an empty name, an unknown name, and an ambiguous name. `get` returns `None` for all three.

## Cache

| Path | Role |
| --- | --- |
| `uiicons.json` | Which icons to embed. Override with `UIICONS_CONFIG`. |
| `.uiicons/cache/<provider>/...` | SVG files. Override with `UIICONS_CACHE_DIR`. |
| `.uiicons/cache/_meta/etags.json` | ETags for conditional update requests. |
| `.uiicons/cache/_meta/aliases/<provider>.json` | Aliases discovered while updating (Lucide sidecars). |
| `OUT_DIR/uiicons/generated/uiicons.bin` | Packed icons. The macro reads this via `UIICONS_BIN`. |
| `.uiicons/uiicons.schema.json` | JSON schema, written next to the cache directory when it changes. |

The pack is rewritten only when its bytes change, so a no-op rebuild does not touch the included file.

## Updating icons

`uiicons-update` (and `uiicons::update()`) downloads **only the selected SVGs**, not whole repositories. Requests go to `raw.githubusercontent.com`, then to the jsDelivr mirror. They do not use `api.github.com`, so they do not spend the unauthenticated GitHub REST quota. Transient HTTP 429/5xx responses are retried. A stored ETag sends `If-None-Match`.

```text
uiicons-update [--manifest DIR] [--config PATH] [--cache DIR] [--force] [--check]
```

`--check` and `uiicons::check` never open a socket. `build()` downloads only icons that are not cached yet. More in [docs/UPDATING.md](docs/UPDATING.md).

## Web component

Static files are opt-in. `build()`, `build!()`, and a `component` block do not create `public/`.

Any one of these writes filesystem-safe SVGs. A value passed from Rust overrides `export.directory` in the JSON.

`uiicons.json`:

```json
{
  "export": { "directory": "public/uiicons", "component": true },
  "component": { "name": "ui-icon", "icon": "home", "size": "24px", "kind": "stroke" }
}
```

`build.rs` macro (same directory, no `export` block required):

```rust
fn main() {
    if let Err(err) = uiicons::build!(export = "public/uiicons") {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
```

Or `BuildOptions`, which is what the macro sets:

```rust
fn main() -> Result<(), uiicons::Error> {
    let mut options = uiicons::BuildOptions::from_env()?;
    options.export_directory = Some("public/uiicons".into());
    uiicons::build_with(options)
}
```

`build!()` with no arguments only embeds icons. `kind` in `component` is the CSS mode (`stroke`, `fill`, or `none`), kept because older examples used that field. It is not a provider kind. `color` is the same field. The build writes one SVG per filesystem-safe name, plus `ui-icon.js` when `component` is set or `export.component` is true. Qualified names such as `lucide:house` are not written as files; use them from Rust. Serve the export directory at the site root and load `ui-icon.js`:

```html
<script type="module" src="/uiicons/ui-icon.js"></script>
<ui-icon name="home"></ui-icon>
```

A static copy of the element lives in `examples/js-component.js`.

## Adding a provider

Add one entry in `src/providers.rs`, document its license in `LICENSES.md` and `docs/PROVIDERS.md`, and extend the path tests. No build-script changes are required. The design notes are in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## License

The crate is MIT OR Apache-2.0. Icon artwork is not part of that license. Read [LICENSES.md](LICENSES.md) before redistributing SVGs.
