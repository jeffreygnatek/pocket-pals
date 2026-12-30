// The shell only sees a named mesh, a pose and a hit region. Model-specific
// details (including any future imported meshes) belong here.
use glam::{vec3 as v, Mat4, Vec3};
use serde::Deserialize;
use std::f32::consts::{PI, TAU};

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Shape {
    Cat,
    Bunny,
}

#[derive(Deserialize)]
pub struct Profile {
    pub name: String,
    shape: Shape,
    coat: String,
    cream: String,
    mark: String,
    blush: String,
    collar: String,
}
impl Profile {
    pub fn parse(s: &str) -> Option<Self> {
        let p: Self = serde_json::from_str(s).ok()?;
        if p.name.trim().is_empty() || p.name.contains('\0') || p.name.len() > 64 {
            return None;
        }
        for c in [&p.coat, &p.cream, &p.mark, &p.blush, &p.collar] {
            if c.len() != 7
                || !c.starts_with('#')
                || !c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            {
                return None;
            }
        }
        Some(p)
    }
}
fn rgb(hex: &str) -> Vec3 {
    let n = u32::from_str_radix(&hex[1..], 16).unwrap();
    v((n >> 16) as f32, ((n >> 8) & 255) as f32, (n & 255) as f32) / 255.
}
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub p: [f32; 3],
    pub color: [f32; 3],
    pub part: u32,
}
#[derive(Default)]
pub struct Mesh {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
}
#[repr(u32)]
#[derive(Clone, Copy)]
enum Part {
    Body,
    Head,
    Eye,
    Tail,
    Closed,
    Foot,
}
use Part::*;
pub const BONES: usize = 6;
pub type Pose = [Mat4; BONES];
#[derive(Default, Clone, Copy)]
pub struct Motion {
    pub lift: f32,
    pub tilt: f32,
    pub blink: f32,
    pub tail: f32,
    pub squash: f32,
    pub yaw: f32,
}
fn pivot(pos: Vec3, m: Mat4) -> Mat4 {
    Mat4::from_translation(pos) * m * Mat4::from_translation(-pos)
}
pub fn pose(m: Motion) -> Pose {
    let base = Mat4::from_translation(v(0., m.lift, 0.))
        * pivot(
            v(0., -0.87, 0.),
            Mat4::from_scale(v(1. + m.squash * 0.6, 1. - m.squash, 1.)),
        );
    let head = base
        * pivot(
            v(0., 0.01, 0.),
            Mat4::from_rotation_z(m.tilt) * Mat4::from_rotation_y(m.yaw),
        );
    let eye = head * pivot(v(0., 0.06, 0.), Mat4::from_scale(v(1., 1. - m.blink, 1.)));
    let tail = base * pivot(v(0.45, -0.68, 0.), Mat4::from_rotation_z(m.tail));
    [
        base,
        head,
        eye,
        tail,
        if m.blink >= 0.98 { head } else { Mat4::ZERO },
        base,
    ]
}

impl Mesh {
    fn ball(&mut self, part: Part, c: Vec3, r: Vec3, hue: Vec3) {
        self.oval(part, c, r, hue, 0., 0.);
    }
    // A tapered, rotated ellipsoid. Soft directional light and contact
    // shading are baked just once per model change.
    fn oval(&mut self, part: Part, c: Vec3, r: Vec3, hue: Vec3, rot: f32, taper: f32) {
        let offset = self.verts.len() as u32;
        let n = if r.x > 0.6 {
            112
        } else if r.max_element() > 0.30 {
            48
        } else if r.max_element() > 0.075 {
            24
        } else {
            12
        };
        let (sn, cs) = rot.sin_cos();
        let turn = |a: Vec3| v(a.x * cs - a.y * sn, a.x * sn + a.y * cs, a.z);
        for j in 0..=n / 2 {
            let (y, t) = (PI * (2. * j as f32 / n as f32 - 0.5)).sin_cos();
            for i in 0..=n {
                let (sx, sz) = (TAU * i as f32 / n as f32).sin_cos();
                let w = 1. - taper * y;
                let p = c + turn(r * v(w * t * sx, y, t * sz));
                let normal =
                    turn(v(t * sx / w, y + taper * (t * sx).powi(2) / w, t * sz) / r).normalize();
                let key = normal.dot(v(-0.46, 0.72, 0.52));
                let rim = (1. - normal.z.max(0.)).powi(3);
                let spec = normal.dot(v(-0.28, 0.37, 0.886)).max(0.).powi(18);
                let mut light = 0.86 + 0.16 * key + 0.027 * normal.z;
                if matches!(part, Body) {
                    light -= 0.18 * ((p.y + 0.6) * 4.).clamp(0., 1.);
                }
                if matches!(part, Foot | Body | Tail) {
                    light -= 0.09 * ((-p.y - 0.79) * 12.).clamp(0., 1.);
                }
                let col = hue * v(light, light.powf(1.2), light * 0.79 + 0.21)
                    + v(1., 0.85, 0.78) * (0.085 * rim + 0.055 * spec);
                self.verts.push(Vertex {
                    p: p.to_array(),
                    color: col.min(Vec3::ONE).to_array(),
                    part: part as u32,
                });
                if i < n && j < n / 2 {
                    let a = offset + j * (n + 1) + i;
                    let b = a + n + 1;
                    self.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
                }
            }
        }
    }
    fn curve(&mut self, part: Part, [a, b, c]: [Vec3; 3], width: f32, hue: Vec3, steps: usize) {
        let mut last = a;
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let next = a.lerp(b, t).lerp(b.lerp(c, t), t);
            let d = next - last;
            self.oval(
                part,
                (last + next) * 0.5,
                v(d.length() * 0.58 + width * 0.65, width, width),
                hue,
                d.y.atan2(d.x),
                0.,
            );
            last = next;
        }
    }
    pub fn new(p: &Profile) -> Self {
        let mut m = Self::default();
        let (coat, cream, mark, blush, collar) = (
            rgb(&p.coat),
            rgb(&p.cream),
            rgb(&p.mark),
            rgb(&p.blush),
            rgb(&p.collar),
        );
        let dark = rgb("#36202B");
        let gold = rgb("#FFB938");
        let cat = p.shape == Shape::Cat;
        if cat {
            let a = v(0.30, -0.72, -0.22);
            let b = v(0.78, -0.83, -0.22);
            let c = v(0.78, -0.40, -0.22);
            let start = m.verts.len() as u32;
            for i in 0..=40 {
                let t = i as f32 / 40.;
                let point = a.lerp(b, t).lerp(b.lerp(c, t), t);
                let dir = (b - a).lerp(c - b, t).normalize();
                let side = v(-dir.y, dir.x, 0.);
                for j in 0..=20 {
                    let (sin, cos) = (TAU * j as f32 / 20.).sin_cos();
                    let normal = side * cos + Vec3::Z * sin;
                    let col = if i >= 37 {
                        cream
                    } else if (24..=27).contains(&i) {
                        coat.lerp(mark, 0.75)
                    } else {
                        coat
                    };
                    let color = col * (0.856 + 0.162 * normal.dot(v(-0.45, 0.65, 0.61)));
                    m.verts.push(Vertex {
                        p: (point + 0.101 * normal).to_array(),
                        color: color.to_array(),
                        part: Tail as u32,
                    });
                    let k = start + 21 * i + j;
                    if i < 40 && j < 20 {
                        m.indices.extend([k, k + 21, k + 1, k + 1, k + 21, k + 22]);
                    }
                }
            }
            m.ball(Tail, c, Vec3::splat(0.101), cream);
        } else {
            m.ball(Tail, v(0.47, -0.625, -0.20), Vec3::splat(0.173), cream);
        }
        m.ball(Body, v(0., -0.495, -0.01), v(0.48, 0.375, 0.38), coat);
        m.ball(Body, v(0., -0.57, 0.17), v(0.312, 0.29, 0.226), cream);
        for s in [-1., 1.] {
            m.oval(
                Foot,
                v(s * 0.31, -0.76, 0.27),
                v(0.163, 0.123, 0.157),
                cream,
                s * 0.12,
                0.,
            );
            m.oval(
                Body,
                v(s * 0.325, -0.497, 0.28),
                v(0.116, 0.181, 0.125),
                coat,
                -s * 0.42,
                0.,
            );
            if cat {
                m.oval(
                    Head,
                    v(s * 0.45, 0.475, -0.015),
                    v(0.209, 0.312, 0.175),
                    coat,
                    -s * 0.39,
                    0.67,
                );
                m.oval(
                    Head,
                    v(s * 0.463, 0.488, 0.076),
                    v(0.139, 0.202, 0.121),
                    blush,
                    -s * 0.39,
                    0.62,
                );
            } else {
                m.oval(
                    Head,
                    v(s * 0.304, 0.575, -0.055),
                    v(0.165, 0.369, 0.14),
                    coat,
                    -s * 0.26,
                    -0.09,
                );
                m.oval(
                    Head,
                    v(s * 0.304, 0.58, 0.005),
                    v(0.105, 0.303, 0.1),
                    blush,
                    -s * 0.26,
                    0.,
                );
            }
        }
        m.ball(Body, v(0., -0.307, 0.175), v(0.398, 0.096, 0.272), collar);
        m.ball(Body, v(0., -0.432, 0.45), Vec3::splat(0.086), gold);
        m.ball(Body, v(0., -0.447, 0.531), Vec3::splat(0.016), dark);
        m.ball(Body, v(-0.026, -0.398, 0.525), Vec3::splat(0.014), cream);
        let start = m.verts.len();
        m.oval(
            Head,
            v(0., 0.124, 0.),
            v(0.68, 0.486, 0.499),
            coat,
            0.,
            0.095,
        );
        if cat {
            for pt in &mut m.verts[start..] {
                let [x, y, z] = pt.p;
                if y < 0.30 || z < -0.1 {
                    continue;
                }
                let rel = (y - 0.30) / 0.31;
                let center = (x / 0.159).round().clamp(-1., 1.);
                let stripe = ((x - center * 0.159) / 0.058).powi(2)
                    + ((1. - rel) / (0.757 - center.abs() * 0.181)).powi(2);
                let weight = ((1.1 - stripe) * 3.4).clamp(0., 1.);
                pt.color = Vec3::from(pt.color).lerp(mark, weight * 0.90).to_array();
            }
        }
        m.oval(
            Head,
            v(0., -0.127, 0.294),
            v(0.428, 0.217, 0.218),
            cream,
            0.,
            -0.21,
        );
        for s in [-1., 1.] {
            m.oval(
                Head,
                v(s * 0.389, -0.046, 0.383),
                v(0.085, 0.043, 0.03),
                blush,
                s * 0.085,
                0.,
            );
            m.ball(Eye, v(s * 0.257, 0.06, 0.455), v(0.075, 0.098, 0.051), dark);
            m.ball(
                Eye,
                v(s * 0.257 - 0.022, 0.096, 0.5),
                Vec3::splat(0.022),
                Vec3::splat(1.35),
            );
            m.ball(
                Eye,
                v(s * 0.257 + 0.022, 0.027, 0.502),
                Vec3::splat(0.010),
                rgb("#FFDCC4"),
            );
            m.curve(
                Closed,
                [
                    v(s * 0.19, 0.066, 0.493),
                    v(s * 0.254, 0.001, 0.493),
                    v(s * 0.319, 0.066, 0.493),
                ],
                0.012,
                dark,
                8,
            );
            m.curve(
                Head,
                [
                    v(0., -0.059, 0.526),
                    v(s * 0.049, -0.134, 0.526),
                    v(s * 0.098, -0.066, 0.526),
                ],
                0.011,
                dark,
                8,
            );
            if cat {
                for j in [0., 1.] {
                    m.oval(
                        Head,
                        v(s * 0.6, -0.056 - j * 0.084, 0.278),
                        v(0.128 - j * 0.022, 0.010, 0.01),
                        dark,
                        s * (0.10 - j * 0.32),
                        0.,
                    );
                }
            }
        }
        m.oval(
            Head,
            v(0., -0.033, 0.52),
            v(0.046, 0.033, 0.028),
            rgb("#81404B"),
            0.,
            -0.43,
        );
        m
    }
}
