//! What all the kits are read with: their tars, opened for render-engine's kit reader, and the
//! images of a material.

use render_engine::material::TextureData;
use render_engine_kits::scene::TextureRef;
use render_engine_kits::texture::Encoding;
use std::collections::HashMap;

/// A kit with its files at hand.
pub type Kit = render_engine_kits::Kit<HashMap<String, Vec<u8>>>;

/// Opens a kit's tar.
pub fn open(tar: &[u8]) -> Result<Kit, String> {
    Kit::open(unpack(tar)?).map_err(|error| error.to_string())
}

/// The files of a tar.
pub fn unpack(tar: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    const BLOCK: usize = 512;
    let mut files = HashMap::new();
    let mut at = 0;
    while let Some(header) = tar.get(at..at + BLOCK) {
        if header[0] == 0 {
            break;
        }
        let text = |from: usize, len: usize| {
            let field = &header[from..from + len];
            let end = field.iter().position(|&b| b == 0).unwrap_or(len);
            String::from_utf8_lossy(&field[..end]).trim().to_owned()
        };
        let size = usize::from_str_radix(&text(124, 12), 8).map_err(|_| "a bad tar".to_owned())?;
        let (name, prefix) = (text(0, 100), text(345, 155));
        let body = tar
            .get(at + BLOCK..at + BLOCK + size)
            .ok_or("a tar cut short")?;
        if matches!(header[156], b'0' | 0) {
            let name = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            files.insert(name, body.to_vec());
        }
        at += BLOCK + size.div_ceil(BLOCK) * BLOCK;
    }
    Ok(files)
}

/// An image of a material, unpacked, which every GPU reads, and sharp at a slant.
pub fn image(kit: &Kit, texture: Option<&TextureRef>) -> Result<TextureData, String> {
    let mut image = kit
        .texture_data(texture.ok_or("a texture is missing")?, Encoding::Rgba8)
        .map_err(|error| error.to_string())?;
    image.sampler.anisotropy_clamp = Some(8);
    Ok(image)
}

/// A material's occlusion, roughness and metalness with half the colour's texels: they vary
/// slowly, and the GPU holds them unpacked.
pub fn surface(kit: &Kit, texture: Option<&TextureRef>) -> Result<TextureData, String> {
    let mut image = image(kit, texture)?;
    if image.levels.len() > 1 {
        image.levels.remove(0);
        image.width = (image.width / 2).max(1);
        image.height = (image.height / 2).max(1);
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tars_are_read() {
        let mut tar = vec![0; 1536];
        tar[..5].copy_from_slice(b"a.txt");
        tar[124..135].copy_from_slice(b"00000000003");
        tar[512..515].copy_from_slice(b"abc");
        assert_eq!(unpack(&tar).unwrap()["a.txt"], b"abc");
        assert!(unpack(&tar[..513]).is_err());
    }
}
