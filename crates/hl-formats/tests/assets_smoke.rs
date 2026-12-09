//! Verificación de los parsers contra los assets locales del usuario.
//!
//! Los assets son la copia comprada de Steam (AppID 70) y **no** se versionan.
//! Si no existen, cada test se salta con un aviso: no descarga nada.

use std::path::{Path, PathBuf};

use hl_formats::bsp::Bsp;
use hl_formats::pak::Pak;
use hl_formats::sprite::Sprite;
use hl_formats::wad::{TYP_MIPTEX, TYP_PALETTE, Wad};
use hl_formats::wav::Wav;

fn assets_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("HL_ASSETS_DIR") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            return Some(path);
        }
    }

    let fallback = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    fallback.is_dir().then_some(fallback)
}

fn collect_files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, extension, out);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            out.push(path);
        }
    }
}

fn load(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|error| panic!("no se pudo leer {path:?}: {error}"))
}

#[test]
fn parses_every_map_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets no encontrados: test de mapas omitido");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve/maps"), "bsp", &mut files);
    assert!(!files.is_empty(), "no hay mapas en {:?}", assets);

    let mut textures = 0usize;
    for path in &files {
        let bsp = Bsp::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        assert!(!bsp.entities().is_empty(), "{path:?}: sin entidades");
        bsp.planes()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.vertices()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.nodes()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.leaves()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.clip_nodes()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.tex_info()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.faces()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.edges()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.surf_edges()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.mark_surfaces()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bsp.models()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"));

        for texture in bsp
            .textures()
            .unwrap_or_else(|error| panic!("{path:?}: {error}"))
        {
            if texture.is_embedded() {
                for level in 0..4 {
                    let _pixels = bsp
                        .mip_pixels(&texture, level)
                        .unwrap_or_else(|error| panic!("{path:?} {}: {error}", texture.name));
                }
                textures += 1;
            }
        }
    }

    println!(
        "BSP verificados: {} mapas, {textures} texturas embebidas",
        files.len()
    );
}

#[test]
fn parses_every_wad_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets no encontrados: test de WAD omitido");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve"), "wad", &mut files);
    assert!(!files.is_empty(), "no hay WAD en {:?}", assets);

    let mut miptex_count = 0usize;
    for path in &files {
        let wad = Wad::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        for lump in wad.lumps() {
            match lump.kind {
                TYP_MIPTEX => {
                    let miptex = wad
                        .miptex(lump)
                        .unwrap_or_else(|error| panic!("{path:?} {}: {error}", lump.name));
                    assert!(!miptex.levels.is_empty());
                    miptex_count += 1;
                }
                TYP_PALETTE => {
                    wad.palette(lump)
                        .unwrap_or_else(|error| panic!("{path:?} {}: {error}", lump.name));
                }
                _ => {}
            }
        }
    }

    println!(
        "WAD verificados: {} ficheros, {miptex_count} mip textures",
        files.len()
    );
}

#[test]
fn parses_every_pak_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets no encontrados: test de PAK omitido");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets, "pak", &mut files);
    for path in &files {
        let pak = Pak::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        for entry in pak.entries() {
            assert_eq!(pak.read(entry).len(), entry.length);
        }
    }

    println!("PAK verificados: {}", files.len());
}

#[test]
fn parses_every_sprite_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets no encontrados: test de sprites omitido");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve/sprites"), "spr", &mut files);
    assert!(!files.is_empty(), "no hay sprites en {:?}", assets);

    let mut frames = 0usize;
    for path in &files {
        let sprite = Sprite::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        frames += sprite.frames.len();
    }

    println!("SPR verificados: {} sprites, {frames} frames", files.len());
}

#[test]
fn parses_every_sound_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets no encontrados: test de sonidos omitido");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve/sound"), "wav", &mut files);
    assert!(!files.is_empty(), "no hay sonidos en {:?}", assets);

    for path in &files {
        let wav = Wav::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        assert!(wav.channels > 0, "{path:?}: cero canales");
        assert!(wav.sample_rate > 0, "{path:?}: frecuencia cero");
    }

    println!("WAV verificados: {}", files.len());
}
