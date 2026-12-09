//! Parser validation against the user's local assets.
//!
//! The assets are the purchased Steam copy (AppID 70) and are **not**
//! versioned. If they do not exist, each test is skipped with a message:
//! nothing is downloaded.

use std::path::{Path, PathBuf};

use hl_formats::bsp::Bsp;
use hl_formats::mdl::{ID_SEQUENCE_GROUP, ID_STUDIO, Mdl, SequenceGroupData};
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
    std::fs::read(path).unwrap_or_else(|error| panic!("could not read {path:?}: {error}"))
}

#[test]
fn parses_every_map_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: map test skipped");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve/maps"), "bsp", &mut files);
    assert!(!files.is_empty(), "no maps in {assets:?}");

    let mut textures = 0usize;
    for path in &files {
        let bsp = Bsp::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        assert!(!bsp.entities().is_empty(), "{path:?}: no entities");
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
        "BSP checked: {} maps, {textures} embedded textures",
        files.len()
    );
}

#[test]
fn parses_every_wad_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: WAD test skipped");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve"), "wad", &mut files);
    assert!(!files.is_empty(), "no WAD files in {assets:?}");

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
        "WAD checked: {} files, {miptex_count} mip textures",
        files.len()
    );
}

#[test]
fn parses_every_pak_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: PAK test skipped");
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

    println!("PAK checked: {}", files.len());
}

#[test]
fn parses_every_model_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: MDL test skipped");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve/models"), "mdl", &mut files);
    assert!(!files.is_empty(), "no models in {assets:?}");

    let mut bones = 0usize;
    let mut sequences = 0usize;
    let mut textures = 0usize;
    let mut triangles = 0usize;
    let mut groups = 0usize;
    let mut rejected = Vec::new();
    for path in &files {
        let data = load(path);
        let magic = i32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        if magic == ID_SEQUENCE_GROUP {
            SequenceGroupData::parse(data).unwrap_or_else(|error| panic!("{path:?}: {error}"));
            groups += 1;
            continue;
        }
        assert_eq!(magic, ID_STUDIO, "{path:?}: unknown signature");
        // Version 9 is a pre-release leftover (doctor.mdl); Xash3D rejects it.
        let version = i32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        if version != 10 {
            rejected.push(path.clone());
            continue;
        }
        let mdl = Mdl::parse(data).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        bones += mdl.bones().len();
        sequences += mdl.sequences().len();
        for texture in mdl.textures() {
            let pixels = mdl
                .texture_pixels(texture)
                .unwrap_or_else(|error| panic!("{path:?} {}: {error}", texture.name));
            assert_eq!(
                pixels.len(),
                texture.width as usize * texture.height as usize,
                "{path:?} {}: pixel count",
                texture.name
            );
            let palette = mdl
                .texture_palette(texture)
                .unwrap_or_else(|error| panic!("{path:?} {}: {error}", texture.name));
            assert_eq!(palette.len(), 768, "{path:?} {}: palette", texture.name);
            textures += 1;
        }
        for body_part in mdl.body_parts() {
            for model in &body_part.models {
                // Some body part variants are empty in retail models.
                if model.vertices.is_empty() {
                    assert_eq!(model.normals.len(), 0, "{path:?}: normals without vertices");
                    continue;
                }
                for mesh in &model.meshes {
                    // Normal indices address the model normal table; `num_norms`
                    // is the count this mesh uses from it.
                    let normal_count = model.normals.len();
                    let mut drawn = 0usize;
                    for command in &mesh.commands {
                        drawn += command.triangle_count();
                        for vertex in command.vertices() {
                            assert!(
                                vertex.vertex >= 0
                                    && (vertex.vertex as usize) < model.vertices.len(),
                                "{path:?}: vertex index {} outside {} vertices",
                                vertex.vertex,
                                model.vertices.len()
                            );
                            assert!(
                                vertex.normal >= 0 && (vertex.normal as usize) < normal_count,
                                "{path:?}: normal index {} outside {normal_count} normals",
                                vertex.normal
                            );
                            triangles += 1;
                        }
                    }
                    assert_eq!(
                        drawn, mesh.num_triangles as usize,
                        "{path:?}: triangle count"
                    );
                }
            }
        }
    }

    println!(
        "MDL checked: {} files, {groups} animation groups, {bones} bones, {sequences} sequences, {textures} textures, {triangles} triangle corners",
        files.len()
    );
    println!("MDL skipped (pre-release version): {rejected:?}");
}

#[test]
fn parses_every_sprite_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: sprite test skipped");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve/sprites"), "spr", &mut files);
    assert!(!files.is_empty(), "no sprites in {assets:?}");

    let mut frames = 0usize;
    for path in &files {
        let sprite = Sprite::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        frames += sprite.frames.len();
    }

    println!("SPR checked: {} sprites, {frames} frames", files.len());
}

#[test]
fn parses_every_sound_of_the_local_assets() {
    let Some(assets) = assets_dir() else {
        eprintln!("assets not found: sound test skipped");
        return;
    };

    let mut files = Vec::new();
    collect_files(&assets.join("valve/sound"), "wav", &mut files);
    assert!(!files.is_empty(), "no sounds in {assets:?}");

    for path in &files {
        let wav = Wav::parse(load(path)).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        assert!(wav.channels > 0, "{path:?}: zero channels");
        assert!(wav.sample_rate > 0, "{path:?}: zero sample rate");
    }

    println!("WAV checked: {}", files.len());
}
