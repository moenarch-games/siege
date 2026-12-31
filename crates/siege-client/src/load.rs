//! Gets the kits: files that `scripts/fetch-kits.sh` and `scripts/pack-kits.sh` put there, or on a
//! page those beside it. Without one the game plays with its stand-ins.

use crate::kit::{Art, Figures, Kits, Land};

fn said<T>(name: &str, kit: Result<T, String>) -> Option<T> {
    kit.map_err(|error| crate::log(&format!("no {name} kit, drawing stand-ins: {error}")))
        .ok()
}

/// Reads the kits from `target/kits/siege-NAME/kit.tar`, or from `$SIEGE_CASTLE_KIT`,
/// `$SIEGE_GARRISON_KIT`, `$SIEGE_TOWER_KIT` and `$SIEGE_FIELD_KIT`, which may still be being made.
#[cfg(not(target_arch = "wasm32"))]
pub fn kits() -> Kits {
    fn read<T>(
        name: &str,
        ready: fn(&[u8]) -> Result<T, String>,
        other: fn(&[u8]) -> Result<T, String>,
    ) -> Option<T> {
        let chosen = std::env::var_os(format!("SIEGE_{}_KIT", name.to_uppercase()));
        let read = if chosen.is_some() { other } else { ready };
        let path = chosen.unwrap_or_else(|| format!("target/kits/siege-{name}/kit.tar").into());
        let tar = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()));
        said(name, tar.and_then(|tar| read(&tar)))
    }
    Kits {
        castle: read("castle", Art::read, Art::unpinned),
        garrison: read("garrison", Figures::read, Figures::read),
        tower: read("tower", Figures::read, Figures::read),
        field: read("field", Land::read, Land::read),
    }
}

/// Fetches the kits from beside the page.
#[cfg(target_arch = "wasm32")]
pub async fn kits() -> Kits {
    use crate::web::{ask, unpacked};
    let [castle, garrison, tower, field] = ["castle", "garrison", "tower", "field"]
        .map(|name| ask(&format!("siege-{name}/kit.tar.gz")));
    let (castle, garrison) = (unpacked(castle).await, unpacked(garrison).await);
    let (tower, field) = (unpacked(tower).await, unpacked(field).await);
    Kits {
        castle: said("castle", castle.and_then(|tar| Art::read(&tar))),
        garrison: said("garrison", garrison.and_then(|tar| Figures::read(&tar))),
        tower: said("tower", tower.and_then(|tar| Figures::read(&tar))),
        field: said("field", field.and_then(|tar| Land::read(&tar))),
    }
}
