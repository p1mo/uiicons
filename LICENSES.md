# Icon licenses and attribution

`uiicons` is MIT OR Apache-2.0. That license covers this crate's code only.

The crate does **not** vendor SVG files. `uiicons-update` copies the icons you selected into your project's `.uiicons/cache`, and `build()` embeds those bytes in your binary. You are the one redistributing the artwork. Keep the notices below with any copy of those files, and follow the extra restrictions where a license is not a plain MIT/ISC/Apache/CC0 grant.

| Provider id | License | Source |
| --- | --- | --- |
| `bootstrap` | MIT | https://github.com/twbs/icons |
| `devicons` | MIT | https://github.com/devicons/devicon |
| `feather` | MIT | https://github.com/feathericons/feather |
| `google` | Apache-2.0 | https://github.com/google/material-design-icons |
| `heroicons` | MIT | https://github.com/tailwindlabs/heroicons |
| `iconoir` | MIT | https://github.com/iconoir-icons/iconoir |
| `ionicons` | MIT | https://github.com/ionic-team/ionicons |
| `lucide` | ISC | https://github.com/lucide-icons/lucide |
| `phosphor` | MIT | https://github.com/phosphor-icons/core |
| `radix` | MIT | https://github.com/radix-ui/icons |
| `remixicon` | LicenseRef-Remix-Icon-1.0 | https://github.com/Remix-Design/RemixIcon |
| `simpleicons` | CC0-1.0 | https://github.com/simple-icons/simple-icons |
| `tabler` | MIT | https://github.com/tabler/tabler-icons |
| `thesvg` | MIT OR LicenseRef-thesvg-ui-icons | https://github.com/glincker/thesvg |

## Notes that are easy to miss

- **Lucide** is ISC. Icons derived from Feather are also under MIT. Keep both notices when you ship those files. The Lucide repository's `LICENSE` file is the list.
- **Google Material Design Icons** are Apache-2.0. Include the Apache notice if you redistribute the files.
- **Simple Icons** SVGs are CC0. The logos are still trademarks. Do not imply that a brand endorses you.
- **Remix Icon** uses the Remix Icon License 1.0 (not Apache-2.0). Using icons inside an application is allowed. Selling them as a standalone icon pack, building a competing icon library from them, or using one as a logo is not. Attribution is appreciated and not required. Read the upstream `License` file.
- **thesvg** brand SVGs under `public/icons` are per-icon and often MIT, and they remain subject to trademark rules. thesvg's own UI icons use `LicenseRef-thesvg-ui-icons`: shipping a subset inside your product is allowed; republishing them as an icon collection requires the credit described upstream. This crate does not redistribute that collection.
- **Radix Icons** are MIT, copyright WorkOS.
- **Ionicons** are MIT, copyright Ionic.

When a provider and a kind disagree about which file exists (Phosphor `home` is the file `house`, Lucide `home` is the deprecated alias of `house`), the crate resolves the file alias. The bytes you embed are still the upstream file, under that upstream license.
