//! Module icons, drawn in code: a white line drawing per module kind (tinted with the
//! module's colour where they are shown), after the shipyard icons of the web game.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

#[derive(Resource, Default)]
pub struct ModuleIcons(pub HashMap<String, Handle<Image>>);

impl ModuleIcons {
    pub fn get(&self, kind: &str) -> Option<Handle<Image>> {
        self.0.get(kind).cloned()
    }
}

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut icons = ModuleIcons::default();
    for m in &crate::data::data().modules {
        icons.0.insert(m.id.clone(), images.add(icon_image(&m.id)));
    }
    commands.insert_resource(icons);
}

/// A shape's signed distance at p (in icon units, -1..1 across).
enum Shape {
    Ring(Vec2, f32),
    Disc(Vec2, f32),
    Line(Vec2, Vec2),
    /// An arc of a ring: centre, radius, from angle, to angle (radians).
    Arc(Vec2, f32, f32, f32),
}

const STROKE: f32 = 0.075;

fn distance(shape: &Shape, p: Vec2) -> f32 {
    match *shape {
        Shape::Ring(c, r) => ((p - c).length() - r).abs() - STROKE,
        Shape::Disc(c, r) => (p - c).length() - r,
        Shape::Line(a, b) => {
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            (p - (a + ab * t)).length() - STROKE
        }
        Shape::Arc(c, r, a0, a1) => {
            let d = p - c;
            let a = d.y.atan2(d.x);
            if a >= a0 && a <= a1 {
                (d.length() - r).abs() - STROKE
            } else {
                let e0 = c + Vec2::new(a0.cos(), a0.sin()) * r;
                let e1 = c + Vec2::new(a1.cos(), a1.sin()) * r;
                (p - e0).length().min((p - e1).length()) - STROKE
            }
        }
    }
}

fn poly(points: &[Vec2]) -> Vec<Shape> {
    (0..points.len()).map(|i| Shape::Line(points[i], points[(i + 1) % points.len()])).collect()
}

fn shapes(kind: &str) -> Vec<Shape> {
    let v = Vec2::new;
    match kind {
        // Turret: round base and three barrels.
        "minigun" => {
            let mut s = vec![Shape::Ring(v(-0.3, 0.0), 0.42)];
            for y in [-0.14, 0.0, 0.14] {
                s.push(Shape::Line(v(0.1, y), v(0.9, y)));
            }
            s
        }
        // Staff cannon: a glowing orb with a bolt.
        "staff" => vec![Shape::Disc(v(-0.35, 0.0), 0.26), Shape::Ring(v(-0.35, 0.0), 0.5), Shape::Line(v(0.2, 0.0), v(0.9, 0.0))],
        // Ion beam: a beam ending in a burst.
        "beam" => vec![
            Shape::Line(v(-0.9, 0.0), v(0.45, 0.0)),
            Shape::Line(v(0.55, 0.0), v(0.9, 0.0)),
            Shape::Line(v(0.55, -0.3), v(0.85, -0.55)),
            Shape::Line(v(0.55, 0.3), v(0.85, 0.55)),
            Shape::Ring(v(-0.65, 0.0), 0.25),
        ],
        // Missile: body, nose, fins.
        "missile" => vec![
            Shape::Line(v(-0.6, -0.15), v(0.45, -0.15)),
            Shape::Line(v(-0.6, 0.15), v(0.45, 0.15)),
            Shape::Line(v(0.45, -0.15), v(0.85, 0.0)),
            Shape::Line(v(0.45, 0.15), v(0.85, 0.0)),
            Shape::Line(v(-0.6, -0.15), v(-0.85, -0.45)),
            Shape::Line(v(-0.6, 0.15), v(-0.85, 0.45)),
            Shape::Line(v(-0.6, -0.15), v(-0.6, 0.15)),
        ],
        // Drones: three in formation.
        "drones" => vec![Shape::Disc(v(0.45, 0.0), 0.17), Shape::Disc(v(-0.3, 0.45), 0.17), Shape::Disc(v(-0.3, -0.45), 0.17), Shape::Ring(v(0.0, 0.0), 0.8)],
        // Engine: a nozzle with flame lines.
        "engine" => {
            let mut s = poly(&[v(-0.2, -0.3), v(0.3, -0.55), v(0.3, 0.55), v(-0.2, 0.3)]);
            s.push(Shape::Line(v(-0.4, 0.0), v(-0.9, 0.0)));
            s.push(Shape::Line(v(-0.4, 0.2), v(-0.75, 0.32)));
            s.push(Shape::Line(v(-0.4, -0.2), v(-0.75, -0.32)));
            s
        }
        // Shield: a hexagon round a dot.
        "shield" => {
            let pts: Vec<Vec2> = (0..6).map(|i| {
                let a = i as f32 / 6.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_6;
                v(a.cos(), a.sin()) * 0.8
            }).collect();
            let mut s = poly(&pts);
            s.push(Shape::Disc(Vec2::ZERO, 0.14));
            s
        }
        // Targeting computer: crosshair.
        "guidance" => vec![
            Shape::Ring(Vec2::ZERO, 0.55),
            Shape::Line(v(-0.95, 0.0), v(-0.3, 0.0)),
            Shape::Line(v(0.3, 0.0), v(0.95, 0.0)),
            Shape::Line(v(0.0, -0.95), v(0.0, -0.3)),
            Shape::Line(v(0.0, 0.3), v(0.0, 0.95)),
        ],
        // Hyperdrive: a window opening.
        "hyperdrive" => vec![Shape::Ring(Vec2::ZERO, 0.8), Shape::Ring(Vec2::ZERO, 0.48), Shape::Disc(Vec2::ZERO, 0.17)],
        // Scanner: radar sweep.
        "scanner" => vec![
            Shape::Disc(v(-0.6, -0.6), 0.12),
            Shape::Arc(v(-0.6, -0.6), 0.55, 0.0, std::f32::consts::FRAC_PI_2),
            Shape::Arc(v(-0.6, -0.6), 1.0, 0.0, std::f32::consts::FRAC_PI_2),
            Shape::Arc(v(-0.6, -0.6), 1.45, 0.05, 1.5),
        ],
        // Cargo: a crate.
        "cargo" => {
            let mut s = poly(&[v(-0.7, -0.6), v(0.7, -0.6), v(0.7, 0.6), v(-0.7, 0.6)]);
            s.push(Shape::Line(v(-0.7, -0.6), v(0.7, 0.6)));
            s.push(Shape::Line(v(-0.7, 0.6), v(0.7, -0.6)));
            s
        }
        // Tractor: a horseshoe magnet.
        "magnet" => vec![
            Shape::Arc(v(0.0, -0.1), 0.5, -std::f32::consts::PI, 0.0),
            Shape::Line(v(-0.5, -0.1), v(-0.5, 0.75)),
            Shape::Line(v(0.5, -0.1), v(0.5, 0.75)),
            Shape::Line(v(-0.7, 0.75), v(-0.3, 0.75)),
            Shape::Line(v(0.3, 0.75), v(0.7, 0.75)),
        ],
        // Armour: nested diamonds.
        "armor" => {
            let mut s = poly(&[v(0.0, -0.85), v(0.85, 0.0), v(0.0, 0.85), v(-0.85, 0.0)]);
            s.extend(poly(&[v(0.0, -0.45), v(0.45, 0.0), v(0.0, 0.45), v(-0.45, 0.0)]));
            s
        }
        _ => vec![Shape::Ring(Vec2::ZERO, 0.6)],
    }
}

/// Draws a module's icon: white on transparent, 64 pixels square, anti-aliased.
pub fn icon_image(kind: &str) -> Image {
    const N: u32 = 64;
    let list = shapes(kind);
    let mut data = vec![0u8; (N * N * 4) as usize];
    let px = 2.0 / N as f32;
    for y in 0..N {
        for x in 0..N {
            // Icon space: -1..1, y up.
            let p = Vec2::new((x as f32 + 0.5) * px - 1.0, 1.0 - (y as f32 + 0.5) * px) * 1.08;
            let d = list.iter().map(|s| distance(s, p)).fold(f32::MAX, f32::min);
            let a = (0.5 - d / px).clamp(0.0, 1.0);
            let i = ((y * N + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_module_has_a_drawn_icon() {
        for m in &crate::data::data().modules {
            let img = super::icon_image(&m.id);
            let data = img.data.as_ref().unwrap();
            let inked = data.chunks(4).filter(|p| p[3] > 128).count();
            assert!(inked > 120, "{} icon has {} inked pixels", m.id, inked);
        }
    }
}
