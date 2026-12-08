# Names and aliases

One SVG is stored once. Every name is a key in a map from a normalized string to a blob index.

## Normalization

Lookup and insertion trim whitespace and lowercase the rest. `Home`, ` home `, and `home` match. Colons and slashes stay, so these are different names:

- `home`
- `lucide:house`
- `lucide:default:house`
- `google:sharp:action/123`

Empty names and names with control characters are rejected. Provider ids used in qualified names are the canonical ids (`simpleicons`, not `simple-icons`).

## Where names come from

For an entry like:

```json
{
  "aliases": { "start": "home" },
  "icons": {
    "home": {
      "source": "lucide",
      "icon": "home",
      "aliases": ["house-home"]
    }
  }
}
```

the Lucide file is `icons/house.svg` because `home` is a file alias of `house`. The pack then contains:

| Name | Class |
| --- | --- |
| `home` | explicit canonical key |
| `house-home` | explicit per-icon alias |
| `start` | explicit global alias |
| `house` | automatic stem |
| `lucide:home` | automatic `provider:key` |
| `lucide:house` | automatic `provider:icon` |
| `lucide:default:house` | automatic `provider:kind:icon` |

`icons.get("home")` and `icons.get("lucide:house")` return the same `&[u8]` (pointer-equal).

Global aliases refer to a canonical key. A dangling global alias is a build error. Per-icon `aliases` and the top-level map are the supported way to add your own names. `IconPackBuilder::add_global_alias` does the same for an in-memory pack.

## Collisions

Explicit versus explicit, different bytes: the build fails and names both canonical keys.

Explicit versus automatic: the explicit name wins. The automatic registration is dropped. The other icon remains available under its key and its qualified names.

Automatic versus automatic, same bytes: the name is kept and points at that shared payload.

Automatic versus automatic, different bytes: the name is stored as ambiguous.

```rust
match icons.try_get("home") {
    Err(uiicons::LookupError::Ambiguous { candidates, .. }) => {
        // candidates are canonical keys, sorted
        let _ = candidates;
    }
    other => { let _ = other; }
}
```

`get` / `find` / `par_find` return `None` for an ambiguous name so a caller cannot accidentally serve the wrong icon. `heroicons:home` and `tabler:home` still resolve.

`icons.ambiguous_names()` lists every ambiguous name. `icons.aliases_of("home")` lists every unique name that points at that key.

## Custom packs

You do not need `uiicons.json` to use aliases:

```rust
use uiicons::{IconPackBuilder, IconSpec};

let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#;
let mut pack = IconPackBuilder::new();
pack.add(IconSpec {
    key: "home",
    svg,
    provider: "lucide",
    kind: "default",
    icon: "house",
    aliases: &["house-home"],
    auto_aliases: &["house"],
})?;
pack.add_global_alias("start", "home")?;
let icons = pack.finish()?;
assert_eq!(icons.icon_count(), 1);
# Ok::<(), uiicons::PackError>(())
```

Pass `provider: ""` when you do not want `provider:name` aliases. An empty provider skips qualified names. A provider id may not contain `:` or `/`.

## What is not aliased

The crate does not invent a universal synonym dictionary across providers. `settings` and `cog` stay distinct unless you alias them or the provider metadata says they are the same file. The built-in file aliases are only the ones covered by tests (`lucide` and `phosphor` `home` → `house`). Lucide's JSON sidecars add more after an update, and only for icons you actually downloaded.
