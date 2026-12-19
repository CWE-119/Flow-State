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
    /// True for closed outward-oriented meshes (enables backface culling).
    closed: bool,
    pub bounds: Aabb,
}

/// Faces meeting at more than this angle keep a hard edge and get an outline.
const CREASE_DEGREES: f32 = 38.;

impl Prepared {
    pub fn new(mesh: &Mesh) -> Option<Prepared> {
        Self::build(mesh, false)
    }

    pub fn new_closed(mesh: &Mesh) -> Option<Prepared> {
        Self::build(mesh, true)
    }

    fn build(mesh: &Mesh, closed: bool) -> Option<Prepared> {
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
            closed,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    /// 1× resolution without supersampling for smooth orbiting/dragging.
    Interactive,
    /// 2×2 supersampled edges when idle or exporting.
    Sharp,
}

#[derive(Clone, Copy)]
struct RasterTri {
    face_index: u32,
    x0: u16,
    x1: u16,
    y0: u16,
    y1: u16,
    w0_base: f32,
    w1_base: f32,
    w0_dx: f32,
    w0_dy: f32,
    w1_dx: f32,
    w1_dy: f32,
    z_c: f32,
    dz0: f32,
    dz1: f32,
    s_c: f32,
    ds0: f32,
    ds1: f32,
}

/// Reusable scratch buffers so orbiting/zooming performs zero large heap allocations.
#[derive(Default)]
pub struct Buffers {
    screen: Vec<F3>,
    depth: Vec<f32>,
    shade: Vec<f32>,
    face: Vec<u32>,
    tris: Vec<RasterTri>,
    bins: Vec<Vec<u32>>,
}

/// Draws the mesh into a `width × height` image at full quality.
pub fn render(
    mesh: &Prepared,
    view: View,
    width: usize,
    height: usize,
    margin: f32,
    style: &Style,
) -> (ColorImage, Projection) {
    render_into(
        mesh,
        view,
        width,
        height,
        margin,
        style,
        Quality::Sharp,
        &mut Buffers::default(),
    )
}

/// Draws the mesh using reusable scratch buffers and selectable supersampling quality.
#[allow(clippy::too_many_arguments)]
pub fn render_into(
    mesh: &Prepared,
    view: View,
    width: usize,
    height: usize,
    margin: f32,
    style: &Style,
    quality: Quality,
    buf: &mut Buffers,
) -> (ColorImage, Projection) {
    let (width, height) = (width.clamp(8, 4096), height.clamp(8, 4096));
    let projection = Projection::new(view, &mesh.bounds, width as f32, height as f32, margin);
    let factor = match quality {
        Quality::Interactive => 1,
        Quality::Sharp => {
            if width * height <= 1_600_000 {
                2
            } else {
                1
            }
        }
    };
    let (w, h) = (width * factor, height * factor);
    let fine = projection.scaled(factor as f32);
    let eye = fine.eye;
    let key = normalize([
        eye[0] + 0.55 * fine.up[0] - 0.45 * fine.right[0],
        eye[1] + 0.55 * fine.up[1] - 0.45 * fine.right[1],
        eye[2] + 0.55 * fine.up[2] - 0.45 * fine.right[2],
    ]);
    let light = |n: F3| 0.28 + 0.52 * dot(n, key).max(0.) + 0.3 * dot(n, eye).max(0.);

    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(12));
    buf.screen.resize(mesh.positions.len(), [0.; 3]);
    if mesh.positions.len() > 8192 {
        let per = mesh.positions.len().div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            for (src, dst) in mesh.positions.chunks(per).zip(buf.screen.chunks_mut(per)) {
                scope.spawn(move || {
                    for (p, out) in src.iter().zip(dst.iter_mut()) {
                        *out = fine.project(*p);
                    }
                });
            }
        });
    } else {
        for (p, out) in mesh.positions.iter().zip(buf.screen.iter_mut()) {
            *out = fine.project(*p);
        }
    }

    let total = w * h;
    if buf.depth.len() != total {
        buf.depth.resize(total, f32::NEG_INFINITY);
        buf.shade.resize(total, 0.0);
        buf.face.resize(total, u32::MAX);
    }

    let rows_per = h.div_ceil(threads).max(1);
    let num_bands = h.div_ceil(rows_per);
    if buf.bins.len() < num_bands {
        buf.bins.resize_with(num_bands, Vec::new);
    }
    for bin in &mut buf.bins[..num_bands] {
        bin.clear();
    }
    buf.tris.clear();

    let w_max = w as isize - 1;
    let h_max = h as isize - 1;
    for (index, t) in mesh.triangles.iter().enumerate() {
        let ndote = dot(mesh.face_normals[index], eye);
        if mesh.closed && ndote < -0.05 {
            continue;
        }
        let a = buf.screen[t[0] as usize];
        let b = buf.screen[t[1] as usize];
        let c = buf.screen[t[2] as usize];
        let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.) as isize;
        let y1 = (a[1].max(b[1]).max(c[1]).ceil() as isize).min(h_max);
        if y1 < y0 || y0 > h_max {
            continue;
        }
        let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.) as isize;
        let x1 = (a[0].max(b[0]).max(c[0]).ceil() as isize).min(w_max);
        if x1 < x0 || x0 > w_max {
            continue;
        }
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-9 {
            continue;
        }
        let inv_area = 1.0 / area;
        let flip = if ndote < 0. { -1. } else { 1. };
        let [i0, i1, i2] = mesh.corner_normals[index].map(|n| light(n.map(|v| v * flip)));
        let px0 = x0 as f32 + 0.5;
        let py0 = y0 as f32 + 0.5;
        let w0_base = ((b[0] - px0) * (c[1] - py0) - (b[1] - py0) * (c[0] - px0)) * inv_area;
        let w1_base = ((c[0] - px0) * (a[1] - py0) - (c[1] - py0) * (a[0] - px0)) * inv_area;
        let tri_idx = buf.tris.len() as u32;
        buf.tris.push(RasterTri {
            face_index: index as u32,
            x0: x0 as u16,
            x1: x1 as u16,
            y0: y0 as u16,
            y1: y1 as u16,
            w0_base,
            w1_base,
            w0_dx: (b[1] - c[1]) * inv_area,
            w0_dy: (c[0] - b[0]) * inv_area,
            w1_dx: (c[1] - a[1]) * inv_area,
            w1_dy: (a[0] - c[0]) * inv_area,
            z_c: c[2],
            dz0: a[2] - c[2],
            dz1: b[2] - c[2],
            s_c: i2,
            ds0: i0 - i2,
            ds1: i1 - i2,
        });
        let b0 = (y0 as usize) / rows_per;
        let b1 = (y1 as usize) / rows_per;
        for bin in &mut buf.bins[b0..=b1] {
            bin.push(tri_idx);
        }
    }

    // Parallel band clear + incremental edge-stepped rasterization.
    let tris = &buf.tris;
    let bins = &buf.bins[..num_bands];
    std::thread::scope(|scope| {
        let bands = buf
            .depth
            .chunks_mut(rows_per * w)
            .zip(buf.shade.chunks_mut(rows_per * w))
            .zip(buf.face.chunks_mut(rows_per * w))
            .zip(bins.iter())
            .enumerate();
        for (band, (((depth, shade), face), bin)) in bands {
            scope.spawn(move || {
                depth.fill(f32::NEG_INFINITY);
                face.fill(u32::MAX);
                let top = band * rows_per;
                let bottom = (top + depth.len() / w).min(h);
                for &tri_idx in bin {
                    let tri = &tris[tri_idx as usize];
                    let ty0 = (tri.y0 as usize).max(top);
                    let ty1 = (tri.y1 as usize).min(bottom - 1);
                    let dy_start = (ty0 - tri.y0 as usize) as f32;
                    let mut w0_row = tri.w0_base + dy_start * tri.w0_dy;
                    let mut w1_row = tri.w1_base + dy_start * tri.w1_dy;
                    let x0 = tri.x0 as usize;
                    let x1 = tri.x1 as usize;
                    for y in ty0..=ty1 {
                        let mut w0 = w0_row;
                        let mut w1 = w1_row;
                        let row_start = (y - top) * w;
                        for slot in (row_start + x0)..=(row_start + x1) {
                            if w0 >= -1e-5 && w1 >= -1e-5 && w0 + w1 <= 1.0 + 1e-5 {
                                let z = tri.z_c + w0 * tri.dz0 + w1 * tri.dz1;
                                if z > depth[slot] {
                                    depth[slot] = z;
                                    shade[slot] = tri.s_c + w0 * tri.ds0 + w1 * tri.ds1;
                                    face[slot] = tri.face_index;
                                }
                            }
                            w0 += tri.w0_dx;
                            w1 += tri.w1_dx;
                        }
                        w0_row += tri.w0_dy;
                        w1_row += tri.w1_dy;
                    }
                }
            });
        }
    });

    // Parallel outline + direct downsample directly into the output image (no intermediate buffer).
    let crease = CREASE_DEGREES.to_radians().cos();
    let step = 3.5 / fine.scale;
    let edge = style.edge.map(f32::from);
    let body = style.body.map(f32::from);
    let bg_f = style
        .background
        .map(|bg| [bg[0] as f32, bg[1] as f32, bg[2] as f32, 255.0]);
    let bg_c = style
        .background
        .map_or(Color32::TRANSPARENT, |[r, g, b]| Color32::from_rgb(r, g, b));
    let depth_all = &buf.depth;
    let shade_all = &buf.shade;
    let face_all = &buf.face;
    let normals = &mesh.face_normals;

    let sample_fine = |fx: usize, fy: usize| -> Option<[f32; 3]> {
        let slot = fy * w + fx;
        let f = face_all[slot];
        if f == u32::MAX {
            return None;
        }
        let d_here = depth_all[slot];
        let n_here = normals[f as usize];
        let mut outline = fx == 0 || fy == 0 || fx + 1 >= w || fy + 1 >= h;
        if !outline {
            for other in [slot + 1, slot - 1, slot + w, slot - w] {
                let g = face_all[other];
                if g == u32::MAX {
                    outline = true;
                    break;
                }
                if g != f {
                    let d_other = depth_all[other];
                    let near = d_here - d_other > step;
                    let bent = dot(n_here, normals[g as usize]) < crease;
                    if near || (bent && d_here >= d_other - step) {
                        outline = true;
                        break;
                    }
                }
            }
        }
        let s = shade_all[slot].clamp(0., 1.25);
        let mut rgb = [
            (body[0] * s).min(255.),
            (body[1] * s).min(255.),
            (body[2] * s).min(255.),
        ];
        if outline {
            rgb[0] = rgb[0] * 0.15 + edge[0] * 0.85;
            rgb[1] = rgb[1] * 0.15 + edge[1] * 0.85;
            rgb[2] = rgb[2] * 0.15 + edge[2] * 0.85;
        }
        Some(rgb)
    };

    let mut pixels = vec![Color32::TRANSPARENT; width * height];
    let out_rows_per = height.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (band, out_slab) in pixels.chunks_mut(out_rows_per * width).enumerate() {
            let sample_fine = &sample_fine;
            scope.spawn(move || {
                let y_start = band * out_rows_per;
                let y_count = out_slab.len() / width;
                if factor == 1 {
                    for dy in 0..y_count {
                        let y = y_start + dy;
                        let row = &mut out_slab[dy * width..(dy + 1) * width];
                        for (x, pixel) in row.iter_mut().enumerate() {
                            *pixel = match sample_fine(x, y) {
                                Some(rgb) => Color32::from_rgb(
                                    rgb[0].round() as u8,
                                    rgb[1].round() as u8,
                                    rgb[2].round() as u8,
                                ),
                                None => bg_c,
                            };
                        }
                    }
                } else {
                    let inv_count = 1.0 / (factor * factor) as f32;
                    for dy in 0..y_count {
                        let y = y_start + dy;
                        let row = &mut out_slab[dy * width..(dy + 1) * width];
                        for (x, pixel) in row.iter_mut().enumerate() {
                            let mut sum = [0f32; 4];
                            for sy in 0..factor {
                                for sx in 0..factor {
                                    if let Some(rgb) = sample_fine(x * factor + sx, y * factor + sy)
                                    {
                                        sum[0] += rgb[0];
                                        sum[1] += rgb[1];
                                        sum[2] += rgb[2];
                                        sum[3] += 255.0;
                                    } else if let Some(bg) = bg_f {
                                        sum[0] += bg[0];
                                        sum[1] += bg[1];
                                        sum[2] += bg[2];
                                        sum[3] += bg[3];
                                    }
                                }
                            }
                            *pixel = Color32::from_rgba_premultiplied(
                                (sum[0] * inv_count).round().clamp(0., 255.) as u8,
                                (sum[1] * inv_count).round().clamp(0., 255.) as u8,
                                (sum[2] * inv_count).round().clamp(0., 255.) as u8,
                                (sum[3] * inv_count).round().clamp(0., 255.) as u8,
                            );
                        }
                    }
                }
            });
        }
    });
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

        // Closed-mesh backface culling and interactive 1x mode match coverage and stay hole-accurate.
        let closed = Prepared::new_closed(&mesh).unwrap();
        let mut scratch = Buffers::default();
        let (fast, _) = render_into(
            &closed,
            View::HOME,
            240,
            160,
            8.,
            &style,
            Quality::Interactive,
            &mut scratch,
        );
        let fast_covered = fast.pixels.iter().filter(|p| p.a() == 255).count();
        assert!(
            (fast_covered as isize - covered as isize).abs() < 400,
            "interactive covered {fast_covered} vs sharp {covered}"
        );
        let (closed_top, closed_proj) = render_into(
            &closed,
            View::Top,
            200,
            120,
            10.,
            &style,
            Quality::Sharp,
            &mut scratch,
        );
        let c = closed_proj.screen([0., 0., 10.]);
        assert_eq!(
            closed_top.pixels[c.y as usize * 200 + c.x as usize].a(),
            0,
            "the hole stays see-through with closed backface culling"
        );
    }
}
