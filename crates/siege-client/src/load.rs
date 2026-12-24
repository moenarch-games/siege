//! Gets the pinned castle kit: a file that `scripts/fetch-castle-kit.sh` put there, or on a page
//! the one beside it. Without it the game plays with its stand-ins.

use crate::kit::Art;

fn read(tar: Result<Vec<u8>, String>) -> Option<Art> {
    tar.and_then(|tar| Art::read(&tar))
        .map_err(|error| crate::log(&format!("no castle kit, drawing stand-ins: {error}")))
        .ok()
}

/// Reads the kit from `$SIEGE_CASTLE_KIT` or `target/siege-castle/kit.tar`.
#[cfg(not(target_arch = "wasm32"))]
pub fn art() -> Option<Art> {
    let path = std::env::var_os("SIEGE_CASTLE_KIT")
        .unwrap_or_else(|| "target/siege-castle/kit.tar".into());
    read(std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display())))
}

/// Fetches the kit from beside the page.
#[cfg(target_arch = "wasm32")]
pub async fn art() -> Option<Art> {
    read(crate::web::fetch("siege-castle/kit.tar").await)
}
