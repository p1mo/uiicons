# Providers

Each provider is a row in `src/providers.rs`. The config `source` field accepts any alias listed there. Matching ignores case, `-`, and `_`, so `simple-icons` and `SimpleIcons` both mean `simpleicons`. Qualified names always use the canonical id: `simpleicons:rust`, not `simple-icons:rust`.

`kind` defaults to `default`. A kind is a style or a size, not a second icon name.

## Name shapes

- **Stem** — one path segment: `house`, `arrow-left`, `rust`.
- **Category** — exactly `category/name`. Required for `google` (`action/home`, `action/123`) and `remixicon` (`Buildings/home-line`). The category is case-sensitive because it is part of the upstream path.

A stem that contains `/`, or a category that contains `..`, is rejected before any file is read.

## Catalog

### `bootstrap`

Bootstrap Icons. Kinds: `default` (`icons/house.svg`), `filled` (`icons/house-fill.svg`). The filled file is the `-fill` suffix, not a directory.

### `devicons`

Devicon. The icon name is the folder (`rust`, `javascript`). Kinds: `default` / `original`, `plain`, `line`, and the matching `*-wordmark` kinds. Not every brand has every variant. The old `public/icons/<name>/default.svg` template did not match the repository and is gone.

### `feather`

One style. `default` and `filled` both read `icons/<name>.svg`. `filled` remains so older configs do not break.

### `google`

Material Design Icons from `google/material-design-icons`. The icon must be `category/name`.

| Kind | Path |
| --- | --- |
| `default`, `filled` | `src/<category>/<name>/materialicons/24px.svg` |
| `outlined` | `.../materialiconsoutlined/24px.svg` |
| `round` | `.../materialiconsround/24px.svg` |
| `sharp` | `.../materialiconssharp/24px.svg` |
| `twotone` | `.../materialiconstwotone/24px.svg` |

`action/123` with kind `sharp` is `src/action/123/materialiconssharp/24px.svg`. The previous template always inserted an extra `action/` segment.

Accepted source names include `mdi`, `material`, and `material-design-icons`.

### `heroicons`

| Kind | Path |
| --- | --- |
| `default`, `outline` | `src/24/outline/<name>.svg` |
| `solid` | `src/24/solid/<name>.svg` |
| `mini` | `src/20/solid/<name>.svg` |
| `micro` | `src/16/solid/<name>.svg` |

`mini` and `micro` were not available before.

### `iconoir`

`default` and `regular` read `icons/regular/<name>.svg`. `solid` reads `icons/solid/<name>.svg`. Many regular icons have no solid file; the update command reports the 404.

### `ionicons`

New. `default` and `filled` read `src/svg/<name>.svg`. `outline` appends `-outline`. `sharp` appends `-sharp`. Pass `home` plus kind `outline`, not `home-outline` plus kind `outline` (that would look for `home-outline-outline.svg`).

### `lucide`

`icons/<name>.svg`. The file for a home icon is `house.svg`. Requesting `home` follows the built-in file alias. The update command also reads `icons/<name>.json` and records Lucide's `aliases` array in the cache. Those discovered names are applied on the next offline build.

### `phosphor`

Weights are kinds: `thin`, `light`, `regular` (`default`), `bold`, `fill` (`filled` is accepted), `duotone`. File names grow a suffix (`house-bold.svg`) except for regular. `home` is a file alias of `house`.

### `radix`

New. One kind, `packages/radix-icons/icons/<name>.svg`. Names are kebab-case (`chevron-right`).

### `remixicon`

`icons/<Category>/<name>.svg`. Example: `Buildings/home-line`. There is a single `default` kind; line and fill are different icon names (`home-line`, `home-fill`), not kinds. License: `LicenseRef-Remix-Icon-1.0`.

### `simpleicons`

`icons/<slug>.svg` on the `develop` branch. Canonical id is `simpleicons`. License `CC0-1.0` for the files; trademarks still apply.

### `tabler`

`default` and `outline` read `icons/outline/<name>.svg`. `filled` reads `icons/filled/<name>.svg`. The filled set is smaller than the outline set.

### `thesvg`

Brand icons under `public/icons/<name>/`. Kinds: `default` and `color` (`default.svg`), `dark`, `light`, `mono`. The old `plain.svg` / `color.svg` paths were wrong. License `MIT OR LicenseRef-thesvg-ui-icons` depending on which artwork you fetch. See `LICENSES.md`.

## Adding a provider

1. Confirm the project publishes raw SVGs and a license you are willing to point users at. Do not vendor the set into this crate.
2. Add a `provider!` entry: ids, git coordinates, branch, license, name shape, kinds, and any file aliases you have actually checked.
3. Add a path assertion in `src/providers.rs` tests.
4. Document the id in this file, the README table, and `LICENSES.md`.
5. `cargo test --all-features`. No GitHub calls are involved in that run.

File aliases are only for names you have verified. A wrong alias hides the real file.
