// Offline reference renderer for comparing models without a graphics device.
use crate::core::model::*;
use glam::{Vec2, Vec3};
pub fn render(profile: &Profile, motion: Motion, size: usize, icon: bool) -> Vec<u8> {
    let mesh = Mesh::new(profile);
    raster(&mesh, motion, size, icon)
}
pub fn raster(mesh: &Mesh, motion: Motion, size: usize, icon: bool) -> Vec<u8> {
    let bones = pose(motion);
    let n = size * 2;
    let mut pixels = vec![Vec3::ZERO; n * n];
    let mut depth = vec![f32::NEG_INFINITY; n * n];
    let pos: Vec<_> = mesh
        .verts
        .iter()
        .map(|a| {
            let p = bones[a.part as usize].transform_point3(Vec3::from(a.p));
            Vec3::new(
                (1. + p.x) * 0.5 * n as f32,
                (1. - p.y) * 0.5 * n as f32,
                p.z,
            )
        })
        .collect();
    for tri in mesh.indices.as_chunks::<3>().0 {
        let i = tri[0] as usize;
        let j = tri[1] as usize;
        let k = tri[2] as usize;
        let (a, b, c) = (pos[i], pos[j], pos[k]);
        let u = (b - a).truncate();
        let w = (c - a).truncate();
        let det = u.perp_dot(w);
        if det.abs() < 0.00001 {
            continue;
        }
        let min = a.min(b).min(c).floor();
        let max = a.max(b).max(c).ceil();
        for y in min.y as usize..(max.y as usize).min(n) {
            for x in min.x as usize..(max.x as usize).min(n) {
                let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let h = d.perp_dot(w) / det;
                let l = u.perp_dot(d) / det;
                let g = 1. - l - h;
                if g.min(l).min(h) < -0.00001 {
                    continue;
                }
                let z = a.z * g + b.z * h + c.z * l;
                let q = x + y * n;
                if z > depth[q] {
                    depth[q] = z;
                    let color = |i: usize| Vec3::from(mesh.verts[i].color);
                    pixels[q] = color(i) * g + color(j) * h + color(k) * l;
                }
            }
        }
    }
    let mut out = vec![];
    for y in 0..size {
        for x in 0..size {
            let mut col = Vec3::ZERO;
            let mut alpha = 0.0_f32;
            for f in [0, 1, n, n + 1] {
                let i = 2 * (y * n + x) + f;
                if depth[i].is_finite() {
                    col += pixels[i];
                    alpha += 1.;
                } else if icon {
                    let pt = (Vec2::new(x as f32, y as f32) + 0.5) / size as f32 * 2. - 1.;
                    if (pt.abs() - 0.53).max(Vec2::ZERO).length() < 0.38 {
                        col += Vec3::new(0.82, 0.947, 0.922) - 0.078 * pt.y;
                        alpha += 1.;
                    }
                }
            }
            out.extend(
                (col * (255. / alpha.max(1.0_f32)))
                    .to_array()
                    .map(|k| k.round() as u8),
            );
            out.push((255. * alpha * 0.25_f32).round() as u8);
        }
    }
    out
}
pub fn save(path: &str, p: &[u8], w: usize, h: usize) {
    let f = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(f, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(p).unwrap();
}
pub fn lineup(pets: &[Profile], path: &str) {
    let size = 384;
    let width = size * pets.len();
    let mut img = vec![0; 4 * size * width];
    for (i, p) in pets.iter().enumerate() {
        let buf = render(
            p,
            Motion {
                tilt: [-0.08, 0.06, 0.1][i % 3],
                blink: if i % 3 == 2 { 1. } else { 0. },
                ..Motion::default()
            },
            size,
            false,
        );
        for (y, row) in buf.chunks_exact(size * 4).enumerate() {
            let start = 4 * (width * y + size * i);
            img[start..start + row.len()].copy_from_slice(row);
        }
    }
    save(path, &img, width, size);
}
