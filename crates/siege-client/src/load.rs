//! Gets the pinned castle kit: a file that `scripts/fetch-castle-kit.sh` put there, or on a page
//! the one beside it. Without it the game plays with its stand-ins.

use crate::kit::Art;

fn read(art: Result<Art, String>) -> Option<Art> {
    art.map_err(|error| crate::log(&format!("no castle kit, drawing stand-ins: {error}")))
        .ok()
}

/// Reads the kit from `target/siege-castle/kit.tar`, or `$SIEGE_CASTLE_KIT`, which may be one
/// that is still being made.
#[cfg(not(target_arch = "wasm32"))]
pub fn art() -> Option<Art> {
    let chosen = std::env::var_os("SIEGE_CASTLE_KIT");
    let read_as = if chosen.is_some() {
        Art::unpinned
    } else {
        Art::read
    };
    let path = chosen.unwrap_or_else(|| "target/siege-castle/kit.tar".into());
    let tar = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()));
    read(tar.and_then(|tar| read_as(&tar)))
}

/// Fetches the kit from beside the page.
#[cfg(target_arch = "wasm32")]
pub async fn art() -> Option<Art> {
    let tar = crate::web::fetch("siege-castle/kit.tar").await;
    read(tar.and_then(|tar| Art::read(&tar)))
}
