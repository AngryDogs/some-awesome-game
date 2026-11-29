//! Mipmaps and anisotropic filtering for textures.
//!
//! Images loaded from glTF files (and the ones the game paints itself) arrive with a single
//! mip level. Seen from a distance, a full-size texture squeezed into a few pixels sparkles
//! and crawls as the ship moves. Each such image gets a full mip chain (averaged in linear
//! light for colour textures) and an anisotropic trilinear sampler as soon as it loads.

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, add_mipmaps);
}

fn add_mipmaps(mut events: EventReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>) {
    let ids: Vec<AssetId<Image>> = events
        .read()
        .filter_map(|e| match e {
            AssetEvent::Added { id } | AssetEvent::LoadedWithDependencies { id } => Some(*id),
            _ => None,
        })
        .collect();
    for id in ids {
        // Look before taking the image mutably, so images that need nothing don't fire a
        // "modified" event and get uploaded again.
        let Some(image) = images.get(id) else { continue };
        if !needs_mips(image) {
            continue;
        }
        if let Some(image) = images.get_mut(id) {
            build_mips(image);
            let d = &image.texture_descriptor;
            debug!("mipmaps: {}x{} -> {} levels", d.size.width, d.size.height, d.mip_level_count);
        }
    }
}

fn needs_mips(image: &Image) -> bool {
    let d = &image.texture_descriptor;
    d.mip_level_count == 1
        && d.size.depth_or_array_layers == 1
        && d.dimension == bevy::render::render_resource::TextureDimension::D2
        && (d.size.width >= 64 || d.size.height >= 64)
        && matches!(d.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm)
        && image.data.as_ref().is_some_and(|data| data.len() == (d.size.width * d.size.height * 4) as usize)
}

fn build_mips(image: &mut Image) {
    let srgb = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    let (mut w, mut h) = (image.texture_descriptor.size.width as usize, image.texture_descriptor.size.height as usize);
    let Some(data) = image.data.take() else { return };
    let to_lin: Vec<f32> = (0..256).map(|v| if srgb { srgb_to_linear(v as f32 / 255.0) } else { v as f32 / 255.0 }).collect();
    let to_srgb: Vec<u8> = (0..4096)
        .map(|i| {
            let lin = i as f32 / 4095.0;
            let v = if srgb { linear_to_srgb(lin) } else { lin };
            (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8
        })
        .collect();
    let mut out = data.clone();
    let mut level: Vec<u8> = data;
    let mut levels = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        let src = &level;
        let to_lin = &to_lin;
        let to_srgb = &to_srgb;
        let downsample_row = |y: usize, row: &mut [u8]| {
            let y0 = (y * 2).min(h - 1);
            let y1 = (y * 2 + 1).min(h - 1);
            for x in 0..nw {
                let x0 = (x * 2).min(w - 1);
                let x1 = (x * 2 + 1).min(w - 1);
                for c in 0..4 {
                    let at = |xx: usize, yy: usize| src[(yy * w + xx) * 4 + c];
                    let px = [at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1)];
                    row[x * 4 + c] = if c == 3 {
                        ((px.iter().map(|&v| v as u32).sum::<u32>() + 2) / 4) as u8
                    } else {
                        let lin = px.iter().map(|&v| to_lin[v as usize]).sum::<f32>() * 0.25;
                        to_srgb[((lin * 4095.0 + 0.5) as usize).min(4095)]
                    };
                }
            }
        };
        // Big levels are split across threads by rows.
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
        if nw * nh >= 256 * 256 && threads > 1 {
            let rows_per = nh.div_ceil(threads);
            std::thread::scope(|s| {
                for (k, chunk) in next.chunks_mut(rows_per * nw * 4).enumerate() {
                    let f = &downsample_row;
                    s.spawn(move || {
                        for (i, row) in chunk.chunks_mut(nw * 4).enumerate() {
                            f(k * rows_per + i, row);
                        }
                    });
                }
            });
        } else {
            for (y, row) in next.chunks_mut(nw * 4).enumerate() {
                downsample_row(y, row);
            }
        }
        out.extend_from_slice(&next);
        level = next;
        w = nw;
        h = nh;
        levels += 1;
    }
    image.data = Some(out);
    image.texture_descriptor.mip_level_count = levels;
    // Keep the texture's wrap mode; filter trilinearly and anisotropically.
    let (u, v) = match &image.sampler {
        ImageSampler::Descriptor(d) => (d.address_mode_u, d.address_mode_v),
        _ => (ImageAddressMode::Repeat, ImageAddressMode::Repeat),
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: u,
        address_mode_v: v,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    #[test]
    fn builds_a_full_chain() {
        let mut image = Image::new_fill(
            Extent3d { width: 256, height: 128, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[200, 100, 50, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        assert!(needs_mips(&image));
        build_mips(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 9);
        let expected: usize = (0..9).map(|l| (256usize >> l).max(1) * (128usize >> l).max(1) * 4).sum();
        let data = image.data.as_ref().unwrap();
        assert_eq!(data.len(), expected);
        // A flat colour stays the same colour all the way down.
        assert_eq!(&data[data.len() - 4..], &[200, 100, 50, 255]);
    }
}
