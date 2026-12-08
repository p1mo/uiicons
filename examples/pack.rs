//! Build a tiny in-memory pack. No provider files and no network.

use uiicons::{IconPackBuilder, IconSpec};

fn main() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"></svg>"#;
    let mut pack = IconPackBuilder::new();
    pack.add(IconSpec {
        key: "home",
        svg,
        provider: "lucide",
        kind: "default",
        icon: "house",
        aliases: &["house-home"],
        auto_aliases: &["house"],
    })
    .expect("home icon");
    let icons = pack.finish().expect("pack");
    println!(
        "{} names, {} payload, canonical {}",
        icons.name_count(),
        icons.icon_count(),
        icons.canonical_name("lucide:house").unwrap_or("missing")
    );
}
