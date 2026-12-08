<div align="center">

# uiicons

**Embed a chosen set of SVG icons in a Rust binary and serve the bytes to a frontend.**

[![Crates.io](https://img.shields.io/crates/v/uiicons?style=for-the-badge)](https://crates.io/crates/uiicons)
[![Documentation](https://img.shields.io/docsrs/uiicons?style=for-the-badge)](https://docs.rs/uiicons)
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

## Basic usage

`uiicons.json`:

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
    if let Err(err) = uiicons::build() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
```

```rust
fn main() {
    let icons = uiicons::embedded_icons!();
    let svg: Option<&[u8]> = icons.get("home");
    let _ = svg;
}
```

`build()` reads `uiicons.json` and does not create one for you. If that file lists icons, the build downloads any that are not cached yet (from `raw.githubusercontent.com`, then jsDelivr — not the GitHub API) and embeds them. Icons you remove from the file are removed from `.uiicons/cache`, so the cache stays the same set. A cache that already matches is left alone. If a download fails, Cargo prints a warning and the build still succeeds with whatever is already cached.

You can still refresh icons yourself:

```text
uiicons-update
```

or, from Rust, `uiicons::update()?`. Then `cargo build` stays offline.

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

In-memory packs use the same rules through `IconPackBuilder`, so custom aliases do not need a provider.

## Errors

`build()` returns `uiicons::Error`. The display text is the message you want in CI. Prefer printing it, as in the `build.rs` above, instead of `unwrap()` (which shows the debug form).

Typical failures:

- `uiicons.json` is missing or has no icons
- unknown `source`
- Google or Remix icon missing `category/name`
- SVG missing from `.uiicons/cache`
- cached file is empty or not an SVG
- explicit alias collision

`try_get` distinguishes an empty name, an unknown name, and an ambiguous name.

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
uiicons-update                  # current directory
uiicons-update --manifest path/to/crate
uiicons-update --force          # ignore ETags
uiicons-update --check          # offline: fail if the cache is incomplete
```

`--check` and `uiicons::build` never dial out. More in [docs/UPDATING.md](docs/UPDATING.md).

## Web component

```json
{
  "export": { "directory": "public/uiicons", "component": true },
  "component": { "name": "ui-icon", "icon": "home", "size": "24px", "kind": "stroke" }
}
```

`kind` here is the CSS mode (`stroke`, `fill`, or `none`), kept because older examples used that field. It is not a provider kind. The build writes one SVG per filesystem-safe name. Qualified names such as `lucide:house` are not written as files; use them from Rust. Serve `public/` at the site root and load `ui-icon.js`:

```html
<script type="module" src="/uiicons/ui-icon.js"></script>
<ui-icon name="home"></ui-icon>
```

A static copy of the element lives in `examples/js-component.js`.

## Adding a provider

Add one entry in `src/providers.rs`, document its license in `LICENSES.md` and `docs/PROVIDERS.md`, and extend the path tests. No build-script changes are required. The design notes are in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## License

The crate is MIT OR Apache-2.0. Icon artwork is not part of that license. Read [LICENSES.md](LICENSES.md) before redistributing SVGs.
