//! A small software renderer for CAD meshes: depth-buffered, shaded with smooth normals
//! that keep sharp creases, outlined at silhouettes and edges, and supersampled.

use super::solid::{Aabb, Mesh};
use eframe::egui::{self, Color32, ColorImage};

type F3 = [f32; 3];

fn dot(a: F3, b: F3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: F3, b: F3) -> F3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(v: F3) -> F3 {
    let length = dot(v, v).sqrt();
    if length < 1e-20 {
        return [0., 0., 1.];
    }
    v.map(|c| c / length)
}

/// A mesh ready to draw: normals worked out once.
pub struct Prepared {
    positions: Vec<F3>,
    triangles: Vec<[u32; 3]>,
    face_normals: Vec<F3>,
    corner_normals: Vec<[F3; 3]>,
    pub bounds: Aabb,
}

/// Faces meeting at more than this angle keep a hard edge and get an outline.
const CREASE_DEGREES: f32 = 38.;

impl Prepared {
    pub fn new(mesh: &Mesh) -> Option<Prepared> {
        let bounds = mesh.bounds()?;
        let positions = mesh.positions.clone();
        let triangles = mesh.triangles.clone();
        let mut areas = Vec::with_capacity(triangles.len());
        let face_normals: Vec<F3> = triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| positions[i as usize]);
                let n = cross(
                    [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                    [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
                );
                areas.push(dot(n, n).sqrt());
                normalize(n)
            })
            .collect();
        // Faces around each vertex, in compressed rows.
        let mut start = vec![0u32; positions.len() + 1];
        for t in &triangles {
            for &v in t {
                start[v as usize + 1] += 1;
            }
        }
        for i in 0..positions.len() {
            start[i + 1] += start[i];
        }
        let mut fill = start.clone();
        let mut around = vec![0u32; triangles.len() * 3];
        for (index, t) in triangles.iter().enumerate() {
            for &v in t {
                around[fill[v as usize] as usize] = index as u32;
                fill[v as usize] += 1;
            }
        }
        let limit = CREASE_DEGREES.to_radians().cos();
        let corner_normals = triangles
            .iter()
            .enumerate()
            .map(|(index, t)| {
                let own = face_normals[index];
                t.map(|v| {
                    let faces = &around[start[v as usize] as usize..start[v as usize + 1] as usize];
                    let mut sum = [0f32; 3];
                    for &f in faces {
                        let n = face_normals[f as usize];
                        if dot(n, own) >= limit {
                            for axis in 0..3 {
                                sum[axis] += n[axis] * areas[f as usize];
                            }
                        }
                    }
                    normalize(sum)
                })
            })
            .collect();
        Some(Prepared {
            positions,
            triangles,
            face_normals,
            corner_normals,
            bounds,
        })
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// Looking at the model from `yaw` degrees around z (0 = from the front, −y) and
    /// `pitch` degrees above, zoomed by `zoom`.
    Orbit {
        yaw: f32,
        pitch: f32,
        zoom: f32,
    },
    Top,
    Front,
    Right,
}

impl View {
    pub const HOME: View = View::Orbit {
        yaw: 32.,
        pitch: 26.,
        zoom: 1.,
    };

    fn basis(self) -> (F3, F3, F3) {
        match self {
            View::Top => ([1., 0., 0.], [0., 1., 0.], [0., 0., 1.]),
            View::Front => ([1., 0., 0.], [0., 0., 1.], [0., -1., 0.]),
            View::Right => ([0., 1., 0.], [0., 0., 1.], [1., 0., 0.]),
            View::Orbit { yaw, pitch, .. } => {
                let (sy, cy) = yaw.to_radians().sin_cos();
                let (sp, cp) = pitch.clamp(-89., 89.).to_radians().sin_cos();
                let eye = [sy * cp, -cy * cp, sp];
                let right = normalize(cross([0., 0., 1.], eye));
                (right, cross(eye, right), eye)
            }
        }
    }
}

/// How model coordinates (mm) land on the image.
#[derive(Clone, Copy, Debug)]
pub struct Projection {
    right: F3,
    up: F3,
    pub eye: F3,
    center: F3,
    /// Pixels per millimetre.
    pub scale: f32,
    origin: [f32; 2],
}

impl Projection {
    /// Fits `bounds` in `width × height` pixels, leaving `margin` pixels free on each side.
    pub fn new(view: View, bounds: &Aabb, width: f32, height: f32, margin: f32) -> Projection {
        let (right, up, eye) = view.basis();
        let center: F3 = std::array::from_fn(|i| ((bounds.min[i] + bounds.max[i]) / 2.) as f32);
        let size = bounds.size().map(|s| s as f32);
        let (room_w, room_h) = (
            (width - 2. * margin).max(8.),
            (height - 2. * margin).max(8.),
        );
        let scale = match view {
            View::Orbit { zoom, .. } => {
                // Framed for the home view and kept while turning, so the part doesn't
                // pump in and out; never closer than the bounding sphere allows by much.
                let (home_right, home_up, _) = View::HOME.basis();
                let extent = |axis: F3| (0..3).map(|i| axis[i].abs() * size[i]).sum::<f32>();
                let home =
                    (room_w / extent(home_right).max(1e-6)).min(room_h / extent(home_up).max(1e-6));
                let radius = dot(size, size).sqrt() / 2.;
                let sphere = room_w.min(room_h) / (2. * radius.max(1e-6));
                home.min(sphere * 1.35) * zoom
            }
            _ => {
                let extent = |axis: F3| (0..3).map(|i| axis[i].abs() * size[i]).sum::<f32>();
                (room_w / extent(right).max(1e-6)).min(room_h / extent(up).max(1e-6))
            }
        };
        Projection {
            right,
            up,
            eye,
            center,
            scale,
            origin: [width / 2., height / 2.],
        }
    }

    /// Pixel position and depth (larger is nearer).
    fn project(&self, p: F3) -> F3 {
        let d = [
            p[0] - self.center[0],
            p[1] - self.center[1],
            p[2] - self.center[2],
        ];
        [
            self.origin[0] + dot(d, self.right) * self.scale,
            self.origin[1] - dot(d, self.up) * self.scale,
            dot(d, self.eye),
        ]
    }

    pub fn screen(&self, p: [f64; 3]) -> egui::Vec2 {
        let [x, y, _] = self.project(p.map(|v| v as f32));
        egui::vec2(x, y)
    }

    /// The on-screen direction of each model axis, for the axis triad.
    pub fn axes(&self) -> [egui::Vec2; 3] {
        std::array::from_fn(|i| {
            let mut axis = [0.; 3];
            axis[i] = 1.;
            egui::vec2(dot(axis, self.right), -dot(axis, self.up))
        })
    }

    fn scaled(&self, factor: f32) -> Projection {
        Projection {
            scale: self.scale * factor,
            origin: self.origin.map(|o| o * factor),
            ..*self
        }
    }
}

pub struct Style {
    pub body: [u8; 3],
    pub edge: [u8; 3],
    /// `None` leaves the background transparent.
    pub background: Option<[u8; 3]>,
}

/// Draws the mesh into a `width × height` image.
pub fn render(
    mesh: &Prepared,
    view: View,
    width: usize,
    height: usize,
    margin: f32,
    style: &Style,
) -> (ColorImage, Projection) {
    let (width, height) = (width.clamp(8, 4096), height.clamp(8, 4096));
    let projection = Projection::new(view, &mesh.bounds, width as f32, height as f32, margin);
    // Supersample small images for smooth edges.
    let factor = if width * height <= 1_600_000 { 2 } else { 1 };
    let (w, h) = (width * factor, height * factor);
    let fine = projection.scaled(factor as f32);
    let screen: Vec<F3> = mesh.positions.iter().map(|p| fine.project(*p)).collect();
    let eye = fine.eye;
    let key = normalize([
        eye[0] + 0.55 * fine.up[0] - 0.45 * fine.right[0],
        eye[1] + 0.55 * fine.up[1] - 0.45 * fine.right[1],
        eye[2] + 0.55 * fine.up[2] - 0.45 * fine.right[2],
    ]);
    let light = |n: F3| 0.28 + 0.52 * dot(n, key).max(0.) + 0.3 * dot(n, eye).max(0.);

    let mut depth = vec![f32::NEG_INFINITY; w * h];
    let mut shade = vec![0f32; w * h];
    let mut face = vec![u32::MAX; w * h];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(12));
    let rows_per = h.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let bands = depth
            .chunks_mut(rows_per * w)
            .zip(shade.chunks_mut(rows_per * w))
            .zip(face.chunks_mut(rows_per * w))
            .enumerate();
        for (band, ((depth, shade), face)) in bands {
            let screen = &screen;
            let light = &light;
            scope.spawn(move || {
                let top = band * rows_per;
                let bottom = (top + depth.len() / w).min(h);
                for (index, t) in mesh.triangles.iter().enumerate() {
                    let [a, b, c] = t.map(|i| screen[i as usize]);
                    let y0 = a[1].min(b[1]).min(c[1]).floor().max(top as f32) as usize;
                    let y1 = (a[1].max(b[1]).max(c[1]).ceil() as isize).min(bottom as isize - 1);
                    if y1 < y0 as isize {
                        continue;
                    }
                    let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.) as usize;
                    let x1 = (a[0].max(b[0]).max(c[0]).ceil() as isize).min(w as isize - 1);
                    if x1 < x0 as isize {
                        continue;
                    }
                    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                    if area.abs() < 1e-9 {
                        continue;
                    }
                    // Back faces of open or inside-out meshes still shade as front faces.
                    let flip = if dot(mesh.face_normals[index], eye) < 0. {
                        -1.
                    } else {
                        1.
                    };
                    let [i0, i1, i2] =
                        mesh.corner_normals[index].map(|n| light(n.map(|c| c * flip)));
                    for y in y0..=y1 as usize {
                        let py = y as f32 + 0.5;
                        for x in x0..=x1 as usize {
                            let px = x as f32 + 0.5;
                            let w0 = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                            let w1 = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                            let w2 = 1. - w0 - w1;
                            if w0 < -1e-5 || w1 < -1e-5 || w2 < -1e-5 {
                                continue;
                            }
                            let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                            let slot = (y - top) * w + x;
                            if z > depth[slot] {
                                depth[slot] = z;
                                shade[slot] = w0 * i0 + w1 * i1 + w2 * i2;
                                face[slot] = index as u32;
                            }
                        }
                    }
                }
            });
        }
    });

    // Colour and outlines.
    let crease = CREASE_DEGREES.to_radians().cos();
    let pixel_mm = 1. / fine.scale;
    let step = 3.5 * pixel_mm;
    let edge = style.edge.map(f32::from);
    let body = style.body.map(f32::from);
    let mut fine_pixels = vec![[0f32; 4]; w * h];
    for y in 0..h {
        for x in 0..w {
            let slot = y * w + x;
            let f = face[slot];
            if f == u32::MAX {
                if let Some(bg) = style.background {
                    fine_pixels[slot] = [bg[0] as f32, bg[1] as f32, bg[2] as f32, 255.];
                }
                continue;
            }
            let mut outline = false;
            for (dx, dy) in [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    outline = true;
                    break;
                }
                let other = ny as usize * w + nx as usize;
                let g = face[other];
                if g == u32::MAX {
                    outline = true;
                    break;
                }
                if g != f {
                    let near = depth[slot] - depth[other] > step;
                    let bent =
                        dot(mesh.face_normals[f as usize], mesh.face_normals[g as usize]) < crease;
                    if near || (bent && depth[slot] >= depth[other] - step) {
                        outline = true;
                        break;
                    }
                }
            }
            let s = shade[slot].clamp(0., 1.25);
            let mut rgb = body.map(|c| (c * s).min(255.));
            if outline {
                rgb = std::array::from_fn(|i| rgb[i] * 0.15 + edge[i] * 0.85);
            }
            fine_pixels[slot] = [rgb[0], rgb[1], rgb[2], 255.];
        }
    }
    // Average down to the output size (colours are opaque or fully transparent, so plain
    // averaging gives premultiplied values).
    let mut pixels = Vec::with_capacity(width * height);
    let count = (factor * factor) as f32;
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0f32; 4];
            for sy in 0..factor {
                for sx in 0..factor {
                    let p = fine_pixels[(y * factor + sy) * w + x * factor + sx];
                    for i in 0..4 {
                        sum[i] += p[i] * if i < 3 { p[3] / 255. } else { 1. };
                    }
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / count).round().clamp(0., 255.) as u8);
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    let image = ColorImage::new([width, height], pixels);
    (image, projection)
}

/// PNG bytes of an image (for drawings and exports).
pub fn png(image: &ColorImage) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(image.pixels.len() * 4);
    for pixel in &image.pixels {
        bytes.extend_from_slice(&pixel.to_srgba_unmultiplied());
    }
    let buffer = image::RgbaImage::from_raw(image.size[0] as u32, image.size[1] as u32, bytes)
        .ok_or_else(|| anyhow::anyhow!("The view has the wrong size"))?;
    let mut out = std::io::Cursor::new(Vec::new());
    buffer.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cad::solid::{Affine, Grid, Shape, mesh};

    #[test]
    fn renders_a_shaded_outlined_part() {
        let shape = Shape::Difference(vec![
            Shape::transformed(Affine::translate([0., 0., 5.]), Shape::Box([20., 10., 5.]))
                .unwrap(),
            Shape::transformed(
                Affine::translate([0., 0., -1.]),
                Shape::Cone {
                    h: 12.,
                    r1: 4.,
                    r2: 4.,
                },
            )
            .unwrap(),
        ]);
        let grid = Grid::fit(&shape.bounds().unwrap(), 64, 2_000_000).unwrap();
        let mesh = mesh(&shape, &grid, &Default::default()).unwrap();
        let prepared = Prepared::new(&mesh).unwrap();
        let style = Style {
            body: [160, 180, 210],
            edge: [20, 25, 35],
            background: None,
        };
        let (image, projection) = render(&prepared, View::HOME, 240, 160, 8., &style);
        assert_eq!(image.size, [240, 160]);
        let covered = image.pixels.iter().filter(|p| p.a() == 255).count();
        let empty = image.pixels.iter().filter(|p| p.a() == 0).count();
        assert!(
            covered > 4000 && empty > 4000,
            "{covered} covered, {empty} empty"
        );
        // Outlines are dark; lit faces are light.
        assert!(image.pixels.iter().any(|p| p.a() == 255 && p.r() < 60));
        assert!(image.pixels.iter().any(|p| p.a() == 255 && p.r() > 150));
        // The hole shows through from above.
        let (top, top_projection) = render(&prepared, View::Top, 200, 120, 10., &style);
        let center = top_projection.screen([0., 0., 10.]);
        let pixel = top.pixels[center.y as usize * 200 + center.x as usize];
        assert_eq!(pixel.a(), 0, "the hole is see-through");
        assert!(projection.scale > 0.);
        assert!(png(&top).unwrap().starts_with(b"\x89PNG"));
    }
}
