//! pA: a map's model and texture files read, parsed and decoded on a worker thread (during the map change's fade
//! out), so the frame that builds the map only uploads. `Renderer::load_map_prefetched` takes the result.

use std::collections::{HashMap, HashSet};

use nostalre_formats::gnd::GndFile;
use nostalre_formats::grf::GrfArchive;
use nostalre_formats::rsm::RsmFile;
use nostalre_formats::rsw::{RswFile, RswObject};

pub struct MapPrefetch {
    pub(crate) rsms: HashMap<String, Option<RsmFile>>,
    pub(crate) images: HashMap<String, image::RgbaImage>,
    /// mA: world textures keyed and their mips made (`world_mips`)
    pub(crate) world: HashMap<String, (image::RgbaImage, Vec<image::RgbaImage>)>,
    /// mA: the static models' mesh, built here (the frame only uploads it)
    pub(crate) static_mesh: Option<crate::model::StaticMesh>,
}

/// Reads and parses the map's RSM models and decodes their textures and the ground's, except those in `loaded`
/// (already in the texture cache). mA: `world_mips` (the cache filters world textures: `world_filtering`): the
/// ground's textures and the models' .bmp ones also keyed and their mip chains made here
pub fn prefetch_map(rsw: &RswFile, gnd: &GndFile, grf: &GrfArchive, loaded: &HashSet<String>, world_mips: bool) -> MapPrefetch {
    let mut rsms: HashMap<String, Option<RsmFile>> = HashMap::new();
    let mut names: Vec<String> = gnd.textures.iter().map(|t| nostalre_resources::texture::named(t)).collect();
    for obj in &rsw.objects {
        let RswObject::Model(m) = obj else { continue };
        let rsm_path = format!("data\\model\\{}", m.model_name);
        if rsms.contains_key(&rsm_path) {
            continue;
        }
        // a failure is left to the frame thread's own read (it logs it)
        let rsm = grf.read_file(&rsm_path).ok().and_then(|data| RsmFile::parse(&data).ok());
        if let Some(rsm) = &rsm {
            names.extend(rsm.textures.iter().map(|t| nostalre_resources::texture::named(t)));
            for node in &rsm.nodes {
                names.extend(node.texture_names.iter().map(|t| nostalre_resources::texture::named(t)));
            }
        }
        if rsm.is_some() {
            rsms.insert(rsm_path, rsm);
        }
    }
    let ground: HashSet<String> = gnd.textures.iter().map(|t| nostalre_resources::texture::named(t)).collect();
    let mut images = HashMap::new();
    let mut world = HashMap::new();
    for name in names {
        if loaded.contains(&name) || images.contains_key(&name) || world.contains_key(&name) {
            continue;
        }
        if let Some(mut img) = crate::texture::decode_texture_quiet(&name, grf) {
            if world_mips && (ground.contains(&name) || name.to_ascii_lowercase().ends_with(".bmp")) {
                nostalre_formats::apply_magenta_transparency(img.as_mut());
                let mips = crate::texture::world_mip_levels(&img);
                world.insert(name, (img, mips));
            } else {
                images.insert(name, img);
            }
        }
    }
    // mA: the static models' vertices too (100-360k on a town: tens of ms the frame no longer spends)
    let (static_mesh, rsms) = if rsms.is_empty() {
        (None, rsms)
    } else {
        let (mesh, rsms) = crate::model::prefetch_static_mesh(rsw, gnd, grf, rsms);
        (Some(mesh), rsms)
    };
    MapPrefetch { rsms, images, world, static_mesh }
}
