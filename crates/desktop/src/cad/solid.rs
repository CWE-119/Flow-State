//! Solids as signed distance functions (negative inside), meshed with surface nets.
//!
//! Booleans are exact on the distance field, so differences and intersections never leave
//! cracks. The mesh is a preview and an STL export; its sharp edges are bevelled by about
//! one grid cell, which the engineering numbers report.

use anyhow::{Context, Result, bail, ensure};
use std::sync::atomic::{AtomicBool, Ordering};

pub type V3 = [f64; 3];
type V2 = [f64; 2];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot2(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// A 3×4 affine transform (rotation, scale, shear and translation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [[f64; 4]; 3]);

impl Affine {
    pub const IDENTITY: Affine = Affine([[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]]);

    pub fn translate(v: V3) -> Self {
        let mut m = Self::IDENTITY;
        for (row, value) in m.0.iter_mut().zip(v) {
            row[3] = value;
        }
        m
    }
    pub fn scale(v: V3) -> Self {
        let mut m = Self::IDENTITY;
        for (i, value) in v.into_iter().enumerate() {
            m.0[i][i] = value;
        }
        m
    }
    /// Rotation by `degrees` about `axis` (right-handed).
    pub fn rotate(degrees: f64, axis: V3) -> Self {
        let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if length < 1e-12 {
            return Self::IDENTITY;
        }
        let [x, y, z] = [axis[0] / length, axis[1] / length, axis[2] / length];
        let (s, c) = degrees.to_radians().sin_cos();
        let t = 1. - c;
        Affine([
            [t * x * x + c, t * x * y - s * z, t * x * z + s * y, 0.],
            [t * x * y + s * z, t * y * y + c, t * y * z - s * x, 0.],
            [t * x * z - s * y, t * y * z + s * x, t * z * z + c, 0.],
        ])
    }
    /// Reflection across the plane through the origin with normal `n`.
    pub fn mirror(n: V3) -> Self {
        let length2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
        if length2 < 1e-24 {
            return Self::IDENTITY;
        }
        let mut m = Self::IDENTITY;
        for (i, row) in m.0.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().take(3).enumerate() {
                *cell -= 2. * n[i] * n[j] / length2;
            }
        }
        m
    }
    pub fn apply(&self, p: V3) -> V3 {
        let m = &self.0;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
        ]
    }
    /// `self` after `inner`: applies `inner` first.
    pub fn then(&self, inner: &Affine) -> Affine {
        let (a, b) = (&self.0, &inner.0);
        let mut out = [[0.; 4]; 3];
        for i in 0..3 {
            for j in 0..4 {
                out[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum::<f64>()
                    + if j == 3 { a[i][3] } else { 0. };
            }
        }
        Affine(out)
    }
    pub fn inverse(&self) -> Option<Affine> {
        let m = &self.0;
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        if det.abs() < 1e-12 {
            return None;
        }
        let inv =
            |a: usize, b: usize, c: usize, d: usize| (m[a][b] * m[c][d] - m[a][d] * m[c][b]) / det;
        let r = [
            [inv(1, 1, 2, 2), -inv(0, 1, 2, 2), inv(0, 1, 1, 2)],
            [-inv(1, 0, 2, 2), inv(0, 0, 2, 2), -inv(0, 0, 1, 2)],
            [inv(1, 0, 2, 1), -inv(0, 0, 2, 1), inv(0, 0, 1, 1)],
        ];
        let mut out = [[0.; 4]; 3];
        for i in 0..3 {
            out[i][..3].copy_from_slice(&r[i]);
            out[i][3] = -(0..3).map(|k| r[i][k] * m[k][3]).sum::<f64>();
        }
        Some(Affine(out))
    }
    /// The smallest factor by which the transform stretches any direction. Multiplying a
    /// child's distance by it keeps the field from overestimating distances.
    pub fn min_stretch(&self) -> f64 {
        let m = &self.0;
        // Eigenvalues of the symmetric MᵀM, smallest first (Smith's closed form).
        let mut a = [[0.; 3]; 3];
        for (i, row) in a.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| m[k][i] * m[k][j]).sum();
            }
        }
        let p1 = a[0][1].powi(2) + a[0][2].powi(2) + a[1][2].powi(2);
        let smallest = if p1 < 1e-18 {
            a[0][0].min(a[1][1]).min(a[2][2])
        } else {
            let q = (a[0][0] + a[1][1] + a[2][2]) / 3.;
            let p2 =
                (a[0][0] - q).powi(2) + (a[1][1] - q).powi(2) + (a[2][2] - q).powi(2) + 2. * p1;
            let p = (p2 / 6.).sqrt();
            let b = |i: usize, j: usize| (a[i][j] - if i == j { q } else { 0. }) / p;
            let det = b(0, 0) * (b(1, 1) * b(2, 2) - b(1, 2) * b(2, 1))
                - b(0, 1) * (b(1, 0) * b(2, 2) - b(1, 2) * b(2, 0))
                + b(0, 2) * (b(1, 0) * b(2, 1) - b(1, 1) * b(2, 0));
            let phi = (det / 2.).clamp(-1., 1.).acos() / 3.;
            q + 2. * p * (phi + 2. * std::f64::consts::PI / 3.).cos()
        };
        smallest.max(0.).sqrt()
    }
}

/// An axis-aligned box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: V3,
    pub max: V3,
}

impl Aabb {
    pub fn size(&self) -> V3 {
        sub(self.max, self.min)
    }
    fn union(&self, other: &Aabb) -> Aabb {
        Aabb {
            min: std::array::from_fn(|i| self.min[i].min(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(other.max[i])),
        }
    }
    fn intersection(&self, other: &Aabb) -> Option<Aabb> {
        let min: V3 = std::array::from_fn(|i| self.min[i].max(other.min[i]));
        let max: V3 = std::array::from_fn(|i| self.max[i].min(other.max[i]));
        (0..3)
            .all(|i| min[i] <= max[i])
            .then_some(Aabb { min, max })
    }
    fn transformed(&self, m: &Affine) -> Aabb {
        let mut out: Option<Aabb> = None;
        for corner in 0..8 {
            let p: V3 = std::array::from_fn(|i| {
                if corner >> i & 1 == 0 {
                    self.min[i]
                } else {
                    self.max[i]
                }
            });
            let q = m.apply(p);
            let point = Aabb { min: q, max: q };
            out = Some(out.map_or(point, |box_| box_.union(&point)));
        }
        out.unwrap_or(*self)
    }
}

#[derive(Clone, Debug)]
pub enum Shape {
    Empty,
    /// Centred box with these half sizes.
    Box(V3),
    Sphere(f64),
    /// A cylinder or cone along z from 0 to `h`.
    Cone {
        h: f64,
        r1: f64,
        r2: f64,
    },
    /// Two-dimensional shapes in the xy plane.
    Rect([f64; 2]),
    Circle(f64),
    /// Outlines; holes follow the even-odd rule, as in OpenSCAD.
    Polygon(Vec<Vec<V2>>),
    /// A 2D shape extruded along z from 0 to `h`, turning clockwise by `twist` degrees and
    /// scaling by `scale` towards the top, as `linear_extrude` does.
    Extrude {
        h: f64,
        twist: f64,
        scale: [f64; 2],
        shape: std::boxed::Box<Shape>,
    },
    /// The shape grown by `r` (shrunk when negative), with rounded corners.
    Offset(f64, std::boxed::Box<Shape>),
    /// The wedge between the +x axis and the angle (degrees), around z; unbounded.
    Sector(f64),
    /// A convex solid: the points with `n · p <= h` for every plane, `n` of unit length.
    Planes {
        planes: Vec<(V3, f64)>,
        bounds: Aabb,
    },
    /// A 2D shape (x = radius, y = height) revolved about z.
    Revolve(std::boxed::Box<Shape>),
    Transform {
        forward: Affine,
        inverse: Affine,
        stretch: f64,
        child: std::boxed::Box<Shape>,
    },
    Union(Vec<Shape>),
    /// The first shape minus the others.
    Difference(Vec<Shape>),
    Intersection(Vec<Shape>),
}

const FAR: f64 = 1e9;

impl Shape {
    pub fn union(mut shapes: Vec<Shape>) -> Shape {
        shapes.retain(|shape| !matches!(shape, Shape::Empty));
        match shapes.len() {
            0 => Shape::Empty,
            1 => shapes.pop().unwrap_or(Shape::Empty),
            _ => Shape::Union(shapes),
        }
    }

    pub fn transformed(m: Affine, shape: Shape) -> Result<Shape> {
        if matches!(shape, Shape::Empty) {
            return Ok(Shape::Empty);
        }
        let (forward, child) = match shape {
            Shape::Transform { forward, child, .. } => (m.then(&forward), *child),
            other => (m, other),
        };
        let inverse = forward
            .inverse()
            .context("A transform flattens the model (a scale of zero)")?;
        Ok(Shape::Transform {
            forward,
            inverse,
            stretch: forward.min_stretch(),
            child: std::boxed::Box::new(child),
        })
    }

    pub fn is_2d(&self) -> bool {
        match self {
            Shape::Rect(_) | Shape::Circle(_) | Shape::Polygon(_) => true,
            Shape::Transform { child, .. } | Shape::Offset(_, child) => child.is_2d(),
            Shape::Union(shapes) | Shape::Difference(shapes) | Shape::Intersection(shapes) => {
                shapes.first().is_some_and(Shape::is_2d)
            }
            _ => false,
        }
    }

    pub fn sdf(&self, p: V3) -> f64 {
        match self {
            Shape::Empty => FAR,
            Shape::Box(half) => {
                let q: V3 = std::array::from_fn(|i| p[i].abs() - half[i]);
                let outside = q.iter().map(|v| v.max(0.).powi(2)).sum::<f64>().sqrt();
                outside + q[0].max(q[1]).max(q[2]).min(0.)
            }
            Shape::Sphere(r) => (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - r,
            Shape::Cone { h, r1, r2 } => capped_cone(p, *h, *r1, *r2),
            Shape::Rect(half) => {
                let q = [p[0].abs() - half[0], p[1].abs() - half[1]];
                q[0].max(0.).hypot(q[1].max(0.)) + q[0].max(q[1]).min(0.)
            }
            Shape::Circle(r) => p[0].hypot(p[1]) - r,
            Shape::Polygon(loops) => polygon([p[0], p[1]], loops),
            Shape::Extrude {
                h,
                twist,
                scale,
                shape,
            } => {
                let d = if *twist == 0. && *scale == [1., 1.] {
                    shape.sdf([p[0], p[1], 0.])
                } else {
                    let t = (p[2] / h).clamp(0., 1.);
                    let s = scale.map(|s| (1. + (s - 1.) * t).max(1e-6));
                    let (sin, cos) = (twist * t).to_radians().sin_cos();
                    let q = [cos * p[0] - sin * p[1], sin * p[0] + cos * p[1]];
                    let d = shape.sdf([q[0] / s[0], q[1] / s[1], 0.]) * s[0].min(s[1]);
                    // Twisting and tapering stretch the field; this keeps it a safe bound.
                    let r = shape.bounds().map_or(0., |b| {
                        b.min[0]
                            .abs()
                            .max(b.max[0].abs())
                            .hypot(b.min[1].abs().max(b.max[1].abs()))
                    });
                    let taper = scale[0].max(scale[1]).max(1.) - scale[0].min(scale[1]).min(1.);
                    d / (1. + (r * twist.to_radians() / h).powi(2) + (r * taper / h).powi(2)).sqrt()
                };
                let w = [d, (p[2] - h / 2.).abs() - h / 2.];
                w[0].max(w[1]).min(0.) + w[0].max(0.).hypot(w[1].max(0.))
            }
            Shape::Offset(r, shape) => shape.sdf(p) - r,
            Shape::Sector(angle) => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let (start, end) = (-p[1], cos * p[1] - sin * p[0]);
                if *angle <= 180. {
                    start.max(end)
                } else {
                    start.min(end)
                }
            }
            Shape::Planes { planes, .. } => planes
                .iter()
                .map(|(n, h)| n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - h)
                .fold(-FAR, f64::max),
            Shape::Revolve(shape) => shape.sdf([p[0].hypot(p[1]), p[2], 0.]),
            Shape::Transform {
                inverse,
                stretch,
                child,
                ..
            } => child.sdf(inverse.apply(p)) * stretch,
            Shape::Union(shapes) => shapes.iter().map(|s| s.sdf(p)).fold(FAR, f64::min),
            Shape::Difference(shapes) => {
                let mut shapes = shapes.iter();
                let first = shapes.next().map_or(FAR, |s| s.sdf(p));
                shapes.fold(first, |d, s| d.max(-s.sdf(p)))
            }
            Shape::Intersection(shapes) => shapes.iter().map(|s| s.sdf(p)).fold(-FAR, f64::max),
        }
    }

    /// A box containing the solid; 2D shapes lie in z = 0.
    pub fn bounds(&self) -> Option<Aabb> {
        match self {
            Shape::Empty => None,
            Shape::Box(h) => Some(Aabb {
                min: [-h[0], -h[1], -h[2]],
                max: *h,
            }),
            Shape::Sphere(r) => Some(Aabb {
                min: [-r; 3],
                max: [*r; 3],
            }),
            Shape::Cone { h, r1, r2 } => {
                let r = r1.max(*r2);
                Some(Aabb {
                    min: [-r, -r, 0.],
                    max: [r, r, *h],
                })
            }
            Shape::Rect(h) => Some(Aabb {
                min: [-h[0], -h[1], 0.],
                max: [h[0], h[1], 0.],
            }),
            Shape::Circle(r) => Some(Aabb {
                min: [-r, -r, 0.],
                max: [*r, *r, 0.],
            }),
            Shape::Polygon(loops) => {
                let points = loops.iter().flatten();
                let (mut min, mut max) = ([FAR, FAR, 0.], [-FAR, -FAR, 0.]);
                for p in points {
                    for i in 0..2 {
                        min[i] = min[i].min(p[i]);
                        max[i] = max[i].max(p[i]);
                    }
                }
                (min[0] <= max[0]).then_some(Aabb { min, max })
            }
            Shape::Extrude {
                h,
                twist,
                scale,
                shape,
            } => shape.bounds().map(|b| {
                let grow = scale[0].max(scale[1]).max(1.);
                let (min, max) = if *twist == 0. {
                    (
                        std::array::from_fn(|i| b.min[i].min(b.min[i] * scale[i.min(1)])),
                        std::array::from_fn(|i| b.max[i].max(b.max[i] * scale[i.min(1)])),
                    )
                } else {
                    let r = b.min[0]
                        .abs()
                        .max(b.max[0].abs())
                        .hypot(b.min[1].abs().max(b.max[1].abs()))
                        * grow;
                    ([-r; 3], [r; 3])
                };
                Aabb {
                    min: [min[0], min[1], 0.],
                    max: [max[0], max[1], *h],
                }
            }),
            Shape::Offset(r, shape) => shape.bounds().map(|b| {
                let flat = b.min[2] == b.max[2];
                Aabb {
                    min: [
                        b.min[0] - r,
                        b.min[1] - r,
                        if flat { b.min[2] } else { b.min[2] - r },
                    ],
                    max: [
                        b.max[0] + r,
                        b.max[1] + r,
                        if flat { b.max[2] } else { b.max[2] + r },
                    ],
                }
            }),
            Shape::Sector(_) => None,
            Shape::Planes { bounds, .. } => Some(*bounds),
            Shape::Revolve(shape) => shape.bounds().map(|b| {
                let r = b.min[0].abs().max(b.max[0].abs());
                Aabb {
                    min: [-r, -r, b.min[1]],
                    max: [r, r, b.max[1]],
                }
            }),
            Shape::Transform { forward, child, .. } => {
                child.bounds().map(|b| b.transformed(forward))
            }
            Shape::Union(shapes) => shapes
                .iter()
                .filter_map(Shape::bounds)
                .reduce(|a, b| a.union(&b)),
            Shape::Difference(shapes) => shapes.first().and_then(Shape::bounds),
            // Unbounded parts (sectors) don't limit the box.
            Shape::Intersection(shapes) => {
                let mut boxes = shapes.iter().filter_map(Shape::bounds);
                let first = boxes.next()?;
                boxes.try_fold(first, |a, b| a.intersection(&b))
            }
        }
    }

    /// How far the solid reaches along the unit direction `n` (its support function), or
    /// an upper bound for shapes that aren't convex. `None` when unbounded.
    pub fn support(&self, n: V3) -> Option<f64> {
        let flat = n[0].hypot(n[1]);
        Some(match self {
            Shape::Empty => return None,
            Shape::Box(h) => (0..3).map(|i| n[i].abs() * h[i]).sum(),
            Shape::Sphere(r) => *r,
            Shape::Cone { h, r1, r2 } => (r1 * flat).max(h * n[2] + r2 * flat),
            Shape::Rect(h) => n[0].abs() * h[0] + n[1].abs() * h[1],
            Shape::Circle(r) => r * flat,
            Shape::Polygon(loops) => loops
                .iter()
                .flatten()
                .map(|p| p[0] * n[0] + p[1] * n[1])
                .fold(f64::NEG_INFINITY, f64::max),
            Shape::Extrude {
                h,
                twist,
                scale,
                shape,
            } => {
                if *twist != 0. {
                    let r = shape
                        .support([1., 0., 0.])?
                        .max(shape.support([-1., 0., 0.])?)
                        .hypot(
                            shape
                                .support([0., 1., 0.])?
                                .max(shape.support([0., -1., 0.])?),
                        )
                        * scale[0].max(scale[1]).max(1.);
                    r * flat + (h * n[2]).max(0.)
                } else {
                    let base = shape.support([n[0], n[1], 0.])?;
                    let top = shape.support([n[0] * scale[0], n[1] * scale[1], 0.])?;
                    base.max(h * n[2] + top)
                }
            }
            Shape::Offset(r, shape) => {
                let reach = if shape.is_2d() { flat } else { 1. };
                shape.support(n)? + r * reach
            }
            Shape::Sector(_) => return None,
            // The corners aren't kept; the box is a safe bound.
            Shape::Planes { bounds: b, .. } => (0..3)
                .map(|i| n[i] * if n[i] > 0. { b.max[i] } else { b.min[i] })
                .sum(),
            Shape::Revolve(shape) => shape.support([flat, n[2], 0.])?,
            Shape::Transform { forward, child, .. } => {
                let m = &forward.0;
                let t: V3 = std::array::from_fn(|j| (0..3).map(|i| m[i][j] * n[i]).sum());
                let offset = (0..3).map(|i| m[i][3] * n[i]).sum::<f64>();
                offset + child.support(t)?
            }
            Shape::Union(shapes) => shapes
                .iter()
                .map(|s| s.support(n))
                .try_fold(f64::NEG_INFINITY, |a, b| Some(a.max(b?)))?,
            Shape::Difference(shapes) => shapes.first()?.support(n)?,
            Shape::Intersection(shapes) => shapes
                .iter()
                .filter_map(|s| s.support(n))
                .reduce(f64::min)?,
        })
    }
}

/// Directions for convex approximations: the 26 box and diagonal directions (so flat faces
/// along the axes come out exact), a ring every 5° around z, and a spread over the sphere.
fn directions() -> Vec<V3> {
    let mut out = Vec::new();
    for x in -1..=1i32 {
        for y in -1..=1i32 {
            for z in -1..=1i32 {
                if (x, y, z) != (0, 0, 0) {
                    let v = [x as f64, y as f64, z as f64];
                    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    out.push(v.map(|c| c / l));
                }
            }
        }
    }
    for step in 0..72 {
        let (s, c) = (step as f64 * 5.).to_radians().sin_cos();
        out.push([c, s, 0.]);
    }
    let count = 256;
    let golden = std::f64::consts::PI * (3. - 5f64.sqrt());
    for i in 0..count {
        let z = 1. - 2. * (i as f64 + 0.5) / count as f64;
        let r = (1. - z * z).sqrt();
        let (s, c) = (golden * i as f64).sin_cos();
        out.push([r * c, r * s, z]);
    }
    out
}

/// The convex solid whose reach in every direction is `reach(n)`. Flat inputs give a
/// polygon, drawn exactly from the corners where neighbouring edges meet.
fn convex(flat: bool, reach: impl Fn(V3) -> Option<f64>) -> Option<Shape> {
    if flat {
        let steps = 360;
        let lines: Vec<(V2, f64)> = (0..steps)
            .map(|i| {
                let (s, c) = (i as f64 * 360. / steps as f64).to_radians().sin_cos();
                reach([c, s, 0.]).map(|h| ([c, s], h))
            })
            .collect::<Option<_>>()?;
        let mut points: Vec<V2> = Vec::with_capacity(steps);
        for i in 0..steps {
            let ((a, ha), (b, hb)) = (lines[i], lines[(i + 1) % steps]);
            let det = a[0] * b[1] - a[1] * b[0];
            let p = [(ha * b[1] - hb * a[1]) / det, (a[0] * hb - b[0] * ha) / det];
            if points
                .last()
                .is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > 1e-9)
            {
                points.push(p);
            }
        }
        return Some(Shape::Polygon(vec![points]));
    }
    let planes: Vec<(V3, f64)> = directions()
        .into_iter()
        .map(|n| reach(n).map(|h| (n, h)))
        .collect::<Option<_>>()?;
    let extent = |i: usize, sign: f64| {
        let mut n = [0.; 3];
        n[i] = sign;
        planes.iter().find(|(d, _)| *d == n).map_or(0., |(_, h)| *h)
    };
    let bounds = Aabb {
        min: std::array::from_fn(|i| -extent(i, -1.)),
        max: std::array::from_fn(|i| extent(i, 1.)),
    };
    Some(Shape::Planes { planes, bounds })
}

/// `hull()`: exact for flat shapes, within a fraction of a millimetre on curved parts.
pub fn hull(shapes: &[Shape]) -> Option<Shape> {
    let shapes: Vec<&Shape> = shapes
        .iter()
        .filter(|s| !matches!(s, Shape::Empty))
        .collect();
    let flat = shapes.iter().all(|s| s.is_2d());
    convex(flat, |n| {
        shapes
            .iter()
            .map(|s| s.support(n))
            .try_fold(f64::NEG_INFINITY, |a, b| Some(a.max(b?)))
    })
}

/// `minkowski()`: growing by a sphere or circle keeps every detail; other combinations
/// come out as their convex hull. The flag says whether it was exact.
pub fn minkowski(shapes: Vec<Shape>) -> Option<(Shape, bool)> {
    let mut shapes: Vec<Shape> = shapes
        .into_iter()
        .filter(|s| !matches!(s, Shape::Empty))
        .collect();
    // A round tool (possibly moved) is an offset plus a translation.
    let round = |shape: &Shape| -> Option<(f64, V3)> {
        match shape {
            Shape::Sphere(r) | Shape::Circle(r) => Some((*r, [0.; 3])),
            Shape::Transform { forward, child, .. } => match **child {
                Shape::Sphere(r) | Shape::Circle(r)
                    if forward.min_stretch() > 0.999 && {
                        let m = &forward.0;
                        (0..3).all(|i| (0..3).all(|j| (m[i][j] - f64::from(i == j)).abs() < 1e-9))
                    } =>
                {
                    Some((r, [forward.0[0][3], forward.0[1][3], forward.0[2][3]]))
                }
                _ => None,
            },
            _ => None,
        }
    };
    if shapes.len() >= 2
        && let Some(index) = shapes.iter().rposition(|s| round(s).is_some())
    {
        let (r, shift) = round(&shapes.remove(index))?;
        let rest = minkowski(shapes)?;
        let grown = Shape::Offset(r, std::boxed::Box::new(rest.0));
        let moved = Shape::transformed(Affine::translate(shift), grown).ok()?;
        return Some((moved, rest.1));
    }
    if shapes.len() == 1 {
        return shapes.pop().map(|s| (s, true));
    }
    let flat = shapes.iter().all(|s| s.is_2d());
    convex(flat, |n| shapes.iter().map(|s| s.support(n)).sum()).map(|s| (s, false))
}

/// Exact distance to a capped cone along z from 0 to `h` (Inigo Quilez's formula).
fn capped_cone(p: V3, h: f64, r1: f64, r2: f64) -> f64 {
    let half = h / 2.;
    let q = [p[0].hypot(p[1]), p[2] - half];
    let k1 = [r2, half];
    let k2 = [r2 - r1, 2. * half];
    let ca = [
        q[0] - q[0].min(if q[1] < 0. { r1 } else { r2 }),
        q[1].abs() - half,
    ];
    let t = (dot2([k1[0] - q[0], k1[1] - q[1]], k2) / dot2(k2, k2).max(1e-12)).clamp(0., 1.);
    let cb = [q[0] - k1[0] + k2[0] * t, q[1] - k1[1] + k2[1] * t];
    let sign = if cb[0] < 0. && ca[1] < 0. { -1. } else { 1. };
    sign * dot2(ca, ca).min(dot2(cb, cb)).sqrt()
}

/// Signed distance to polygon outlines, negative inside by the even-odd rule.
fn polygon(p: V2, loops: &[Vec<V2>]) -> f64 {
    let mut distance = f64::INFINITY;
    let mut sign = 1.;
    for points in loops {
        let n = points.len();
        if n < 2 {
            continue;
        }
        let mut j = n - 1;
        for i in 0..n {
            let (vi, vj) = (points[i], points[j]);
            let e = [vj[0] - vi[0], vj[1] - vi[1]];
            let w = [p[0] - vi[0], p[1] - vi[1]];
            let t = (dot2(w, e) / dot2(e, e).max(1e-24)).clamp(0., 1.);
            let b = [w[0] - e[0] * t, w[1] - e[1] * t];
            distance = distance.min(dot2(b, b));
            let c = [p[1] >= vi[1], p[1] < vj[1], e[0] * w[1] > e[1] * w[0]];
            if c.iter().all(|c| *c) || c.iter().all(|c| !*c) {
                sign = -sign;
            }
            j = i;
        }
    }
    sign * distance.sqrt()
}

/// A triangle mesh with outward-facing triangles.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// Enclosed volume by the divergence theorem.
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.positions[i as usize].map(f64::from));
                a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0])
            })
            .sum::<f64>()
            / 6.
    }

    pub fn bounds(&self) -> Option<Aabb> {
        let mut points = self.positions.iter().map(|p| p.map(f64::from));
        let first = points.next()?;
        Some(points.fold(
            Aabb {
                min: first,
                max: first,
            },
            |b, p| b.union(&Aabb { min: p, max: p }),
        ))
    }

    /// Binary STL, in millimetres.
    pub fn stl(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(84 + self.triangles.len() * 50);
        let mut header = [b' '; 80];
        let title = b"Flow State CAD export (mm)";
        header[..title.len()].copy_from_slice(title);
        out.extend_from_slice(&header);
        out.extend_from_slice(&(self.triangles.len() as u32).to_le_bytes());
        for t in &self.triangles {
            let [a, b, c] = t.map(|i| self.positions[i as usize]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-20);
            for value in n.map(|x| x / length).into_iter().chain(a).chain(b).chain(c) {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(&[0, 0]);
        }
        out
    }

    /// Reads ASCII or binary STL.
    pub fn from_stl(bytes: &[u8]) -> Result<Mesh> {
        let mut mesh = Mesh::default();
        let text = std::str::from_utf8(bytes).ok();
        if let Some(text) =
            text.filter(|t| t.trim_start().starts_with("solid") && t.contains("facet"))
        {
            let mut corner = Vec::with_capacity(3);
            for line in text.lines() {
                let mut words = line.split_whitespace();
                if words.next() != Some("vertex") {
                    continue;
                }
                let values: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
                ensure!(values.len() == 3, "An STL vertex needs three numbers");
                corner.push(mesh.positions.len() as u32);
                mesh.positions.push([values[0], values[1], values[2]]);
                if corner.len() == 3 {
                    mesh.triangles.push([corner[0], corner[1], corner[2]]);
                    corner.clear();
                }
            }
        } else {
            ensure!(bytes.len() >= 84, "The STL file is too short");
            let count = u32::from_le_bytes(bytes[80..84].try_into()?) as usize;
            ensure!(
                bytes.len() >= 84 + count * 50,
                "The STL file is shorter than its triangle count"
            );
            for index in 0..count {
                let base = 84 + index * 50 + 12;
                let float = |offset: usize| -> Result<f32> {
                    Ok(f32::from_le_bytes(
                        bytes[base + offset..base + offset + 4].try_into()?,
                    ))
                };
                let start = mesh.positions.len() as u32;
                for corner in 0..3 {
                    let o = corner * 12;
                    mesh.positions
                        .push([float(o)?, float(o + 4)?, float(o + 8)?]);
                }
                mesh.triangles.push([start, start + 1, start + 2]);
            }
        }
        ensure!(!mesh.triangles.is_empty(), "The STL file has no triangles");
        Ok(mesh)
    }
}

/// Points of the sampling grid, at most `budget`; the result also gives the cell size.
pub struct Grid {
    pub origin: V3,
    pub cell: f64,
    pub dims: [usize; 3],
}

impl Grid {
    /// About `resolution` cells along the longest side, at least six across the thinnest.
    pub fn fit(bounds: &Aabb, resolution: usize, budget: usize) -> Result<Grid> {
        let size = bounds.size();
        let longest = size[0].max(size[1]).max(size[2]);
        ensure!(
            longest.is_finite() && longest > 1e-9,
            "The model has no size"
        );
        ensure!(longest < 1e7, "The model is too large to preview");
        let thinnest = size[0].min(size[1]).min(size[2]).max(longest / 400.);
        let mut cell = (longest / resolution as f64).min(thinnest / 6.);
        const PAD: f64 = 2.;
        let dims = |cell: f64| -> [usize; 3] {
            std::array::from_fn(|i| (size[i] / cell).ceil() as usize + 2 * PAD as usize + 1)
        };
        while dims(cell).iter().product::<usize>() > budget {
            cell *= 1.1;
        }
        Ok(Grid {
            origin: std::array::from_fn(|i| bounds.min[i] - PAD * cell),
            cell,
            dims: dims(cell),
        })
    }

    fn point(&self, i: usize, j: usize, k: usize) -> V3 {
        [
            self.origin[0] + i as f64 * self.cell,
            self.origin[1] + j as f64 * self.cell,
            self.origin[2] + k as f64 * self.cell,
        ]
    }
}

/// Runs `work(index, slot)` over `out` on several threads, one contiguous slab each.
fn parallel<T: Send>(out: &mut [T], work: impl Fn(usize, &mut T) + Sync) {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let per = out.len().div_ceil(threads).max(1);
    let work = &work;
    std::thread::scope(|scope| {
        for (chunk, slab) in out.chunks_mut(per).enumerate() {
            scope.spawn(move || {
                for (offset, slot) in slab.iter_mut().enumerate() {
                    work(chunk * per + offset, slot);
                }
            });
        }
    });
}

const SAMPLE_BLOCK: usize = 4;

/// Samples the field on `grid` and marks which 4×4×4 cell blocks can cross the surface.
///
/// Every field here changes by at most the distance moved, so a block whose centre is
/// farther from the surface than the block's half diagonal cannot contain any surface.
/// Points that only belong to such blocks take the centre's value: their sign is right,
/// and no edge that crosses the surface touches them.
fn sample(
    shape: &Shape,
    grid: &Grid,
    cancel: &AtomicBool,
) -> Result<(Vec<f32>, Vec<bool>, [usize; 3])> {
    let [nx, ny, nz] = grid.dims;
    let blocks = [nx, ny, nz].map(|n| (n - 1).div_ceil(SAMPLE_BLOCK).max(1));
    let half = SAMPLE_BLOCK as f64 * grid.cell / 2.;
    let reach = half * 3f64.sqrt() + grid.cell;
    let mut coarse = vec![0f64; blocks.iter().product()];
    parallel(&mut coarse, |index, value| {
        let b = [
            index % blocks[0],
            index / blocks[0] % blocks[1],
            index / (blocks[0] * blocks[1]),
        ];
        let centre: V3 = std::array::from_fn(|a| {
            grid.origin[a] + (b[a] * SAMPLE_BLOCK) as f64 * grid.cell + half
        });
        *value = shape.sdf(centre);
    });
    let b_idx = |bx: usize, by: usize, bz: usize| bx + by * blocks[0] + bz * blocks[0] * blocks[1];
    let near_block: Vec<bool> = coarse.iter().map(|d| d.abs() <= reach).collect();
    // Any cell or grid edge inside a 4×4×4 block whose 3×3×3 neighborhood has no near block
    // has constant sign on all 8 corners and can be skipped during both sampling and meshing.
    let mut active_block = vec![false; coarse.len()];
    for bz in 0..blocks[2] {
        let z0 = bz.saturating_sub(1);
        let z1 = (bz + 1).min(blocks[2] - 1);
        for by in 0..blocks[1] {
            let y0 = by.saturating_sub(1);
            let y1 = (by + 1).min(blocks[1] - 1);
            for bx in 0..blocks[0] {
                let x0 = bx.saturating_sub(1);
                let x1 = (bx + 1).min(blocks[0] - 1);
                'check: for nz_b in z0..=z1 {
                    for ny_b in y0..=y1 {
                        for nx_b in x0..=x1 {
                            if near_block[b_idx(nx_b, ny_b, nz_b)] {
                                active_block[b_idx(bx, by, bz)] = true;
                                break 'check;
                            }
                        }
                    }
                }
            }
        }
    }

    let cancelled = AtomicBool::new(false);
    let mut values = vec![0f32; nx * ny * nz];
    let slice_len = nx * ny;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let k_per = nz.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (band, slab) in values.chunks_mut(k_per * slice_len).enumerate() {
            let coarse = &coarse;
            let near_block = &near_block;
            let active_block = &active_block;
            let cancelled = &cancelled;
            scope.spawn(move || {
                let k_start = band * k_per;
                let k_count = slab.len() / slice_len;
                for dk in 0..k_count {
                    if cancel.load(Ordering::Relaxed) {
                        cancelled.store(true, Ordering::Relaxed);
                    }
                    if cancelled.load(Ordering::Relaxed) {
                        return;
                    }
                    let k = k_start + dk;
                    let bz_own = (k / SAMPLE_BLOCK).min(blocks[2] - 1);
                    let bz_first = if k % SAMPLE_BLOCK == 0 && k > 0 {
                        k / SAMPLE_BLOCK - 1
                    } else {
                        bz_own
                    };
                    let z = grid.origin[2] + k as f64 * grid.cell;
                    let z_slice = &mut slab[dk * slice_len..(dk + 1) * slice_len];
                    for j in 0..ny {
                        let by_own = (j / SAMPLE_BLOCK).min(blocks[1] - 1);
                        let by_first = if j % SAMPLE_BLOCK == 0 && j > 0 {
                            j / SAMPLE_BLOCK - 1
                        } else {
                            by_own
                        };
                        let y = grid.origin[1] + j as f64 * grid.cell;
                        let row = &mut z_slice[j * nx..(j + 1) * nx];
                        for (i, cell) in row.iter_mut().enumerate() {
                            let bx_own = (i / SAMPLE_BLOCK).min(blocks[0] - 1);
                            let own_i = b_idx(bx_own, by_own, bz_own);
                            if !active_block[own_i] {
                                *cell = coarse[own_i] as f32;
                                continue;
                            }
                            let bx_first = if i % SAMPLE_BLOCK == 0 && i > 0 {
                                i / SAMPLE_BLOCK - 1
                            } else {
                                bx_own
                            };
                            let mut near = false;
                            'span: for bz in bz_first..=bz_own {
                                for by in by_first..=by_own {
                                    for bx in bx_first..=bx_own {
                                        if near_block[b_idx(bx, by, bz)] {
                                            near = true;
                                            break 'span;
                                        }
                                    }
                                }
                            }
                            *cell = if near {
                                shape.sdf([grid.origin[0] + i as f64 * grid.cell, y, z]) as f32
                            } else {
                                coarse[own_i] as f32
                            };
                        }
                    }
                }
            });
        }
    });
    if cancelled.load(Ordering::Relaxed) {
        bail!("Cancelled");
    }
    Ok((values, active_block, blocks))
}

/// Meshes `shape` with surface nets on `grid`.
pub fn mesh(shape: &Shape, grid: &Grid, cancel: &AtomicBool) -> Result<Mesh> {
    let (values, active_block, blocks) = sample(shape, grid, cancel)?;
    let [nx, ny, nz] = grid.dims;
    let at = |p: [usize; 3]| values[p[0] + p[1] * nx + p[2] * nx * ny];
    let cells = [nx - 1, ny - 1, nz - 1];
    let cell_index = |c: [usize; 3]| c[0] + c[1] * cells[0] + c[2] * cells[0] * cells[1];
    let b_idx = |bx: usize, by: usize, bz: usize| bx + by * blocks[0] + bz * blocks[0] * blocks[1];
    let mut vertex = vec![u32::MAX; cells.iter().product()];
    let mut mesh = Mesh::default();
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let corner_offset = |c: usize| [c & 1, c >> 1 & 1, c >> 2];
    // One vertex per cell that the surface passes through, at the mean of its edge crossings.
    // Only scan coarse 4×4×4 blocks near the surface (skips ~90% of interior/exterior cells).
    for bz in 0..blocks[2] {
        if cancel.load(Ordering::Relaxed) {
            bail!("Cancelled");
        }
        let k0 = bz * SAMPLE_BLOCK;
        let k1 = (k0 + SAMPLE_BLOCK).min(cells[2]);
        for by in 0..blocks[1] {
            let j0 = by * SAMPLE_BLOCK;
            let j1 = (j0 + SAMPLE_BLOCK).min(cells[1]);
            for bx in 0..blocks[0] {
                if !active_block[b_idx(bx, by, bz)] {
                    continue;
                }
                let i0 = bx * SAMPLE_BLOCK;
                let i1 = (i0 + SAMPLE_BLOCK).min(cells[0]);
                for k in k0..k1 {
                    for j in j0..j1 {
                        for i in i0..i1 {
                            let corners: [f32; 8] = std::array::from_fn(|c| {
                                let o = corner_offset(c);
                                at([i + o[0], j + o[1], k + o[2]])
                            });
                            let inside = corners.iter().filter(|v| **v < 0.).count();
                            if inside == 0 || inside == 8 {
                                continue;
                            }
                            let (mut sum, mut count) = ([0f64; 3], 0.);
                            for (a, b) in EDGES {
                                let (va, vb) = (corners[a], corners[b]);
                                if (va < 0.) == (vb < 0.) {
                                    continue;
                                }
                                let t = f64::from(va / (va - vb));
                                let (pa, pb) = (corner_offset(a), corner_offset(b));
                                for axis in 0..3 {
                                    sum[axis] +=
                                        pa[axis] as f64 + (pb[axis] as f64 - pa[axis] as f64) * t;
                                }
                                count += 1.;
                            }
                            let origin = grid.point(i, j, k);
                            vertex[cell_index([i, j, k])] = mesh.positions.len() as u32;
                            mesh.positions.push(std::array::from_fn(|axis| {
                                (origin[axis] + sum[axis] / count * grid.cell) as f32
                            }));
                        }
                    }
                }
            }
        }
    }
    // One quad per grid edge that crosses the surface, joining the four cells around it.
    for bz in 0..blocks[2] {
        let k0 = bz * SAMPLE_BLOCK;
        let k1 = (k0 + SAMPLE_BLOCK).min(cells[2]);
        for by in 0..blocks[1] {
            let j0 = by * SAMPLE_BLOCK;
            let j1 = (j0 + SAMPLE_BLOCK).min(cells[1]);
            for bx in 0..blocks[0] {
                if !active_block[b_idx(bx, by, bz)] {
                    continue;
                }
                let i0 = bx * SAMPLE_BLOCK;
                let i1 = (i0 + SAMPLE_BLOCK).min(cells[0]);
                for k in k0..k1 {
                    for j in j0..j1 {
                        for i in i0..i1 {
                            let base = [i, j, k];
                            let here = at(base);
                            for axis in 0..3 {
                                let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                                // The four cells need indices base−1 and base along b and c.
                                if base[axis] >= cells[axis]
                                    || base[b] == 0
                                    || base[c] == 0
                                    || base[b] >= cells[b]
                                    || base[c] >= cells[c]
                                {
                                    continue;
                                }
                                let mut next = base;
                                next[axis] += 1;
                                if (here < 0.) == (at(next) < 0.) {
                                    continue;
                                }
                                let cell_at = |db: usize, dc: usize| {
                                    let mut index = base;
                                    index[b] = index[b] + db - 1;
                                    index[c] = index[c] + dc - 1;
                                    vertex[cell_index(index)]
                                };
                                // Counter-clockwise seen from +axis, since (axis, b, c) is right-handed.
                                let quad =
                                    [cell_at(0, 0), cell_at(1, 0), cell_at(1, 1), cell_at(0, 1)];
                                if quad.contains(&u32::MAX) {
                                    continue;
                                }
                                // Faces point outward: along +axis when the inside is at `base`.
                                let [q0, q1, q2, q3] = if here < 0. {
                                    quad
                                } else {
                                    [quad[0], quad[3], quad[2], quad[1]]
                                };
                                mesh.triangles.push([q0, q1, q2]);
                                mesh.triangles.push([q0, q2, q3]);
                            }
                        }
                    }
                }
            }
        }
    }
    ensure!(
        !mesh.triangles.is_empty(),
        "The model has no surface at this resolution"
    );
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(shape: &Shape, resolution: usize) -> (Mesh, Grid) {
        let bounds = shape.bounds().expect("bounded");
        let grid = Grid::fit(&bounds, resolution, 4_000_000).expect("grid");
        let mesh = mesh(shape, &grid, &AtomicBool::new(false)).expect("mesh");
        (mesh, grid)
    }

    #[test]
    fn primitive_distances_are_exact() {
        let cube = Shape::Box([1., 2., 3.]);
        assert!((cube.sdf([0., 0., 0.]) + 1.).abs() < 1e-9);
        assert!((cube.sdf([2., 0., 0.]) - 1.).abs() < 1e-9);
        let cone = Shape::Cone {
            h: 2.,
            r1: 1.,
            r2: 1.,
        };
        assert!((cone.sdf([2., 0., 1.]) - 1.).abs() < 1e-9);
        assert!((cone.sdf([0., 0., 3.]) - 1.).abs() < 1e-9);
        let square_with_hole = Shape::Polygon(vec![
            vec![[0., 0.], [4., 0.], [4., 4.], [0., 4.]],
            vec![[1., 1.], [3., 1.], [3., 3.], [1., 3.]],
        ]);
        assert!(square_with_hole.sdf([0.5, 2., 0.]) < 0.);
        assert!(square_with_hole.sdf([2., 2., 0.]) > 0.);
    }

    #[test]
    fn transforms_compose_and_invert() {
        let m = Affine::translate([1., 2., 3.]).then(&Affine::rotate(90., [0., 0., 1.]));
        let p = m.apply([1., 0., 0.]);
        assert!((p[0] - 1.).abs() < 1e-9 && (p[1] - 3.).abs() < 1e-9);
        let back = m.inverse().unwrap().apply(p);
        assert!((back[0] - 1.).abs() < 1e-9 && back[1].abs() < 1e-9);
        assert!((Affine::scale([2., 3., 0.5]).min_stretch() - 0.5).abs() < 1e-9);
        assert!((Affine::rotate(33., [1., 2., 3.]).min_stretch() - 1.).abs() < 1e-6);
        let mirrored = Affine::mirror([1., 0., 0.]).apply([2., 1., 1.]);
        assert_eq!(mirrored, [-2., 1., 1.]);
    }

    #[test]
    fn a_plate_with_a_hole_meshes_to_the_right_volume() {
        // 40 × 30 × 5 plate with a 10 mm hole: 6000 − 25π·5 ≈ 5607 mm³.
        let plate = Shape::Difference(vec![
            Shape::transformed(
                Affine::translate([20., 15., 2.5]),
                Shape::Box([20., 15., 2.5]),
            )
            .unwrap(),
            Shape::transformed(
                Affine::translate([20., 15., -1.]),
                Shape::Cone {
                    h: 7.,
                    r1: 5.,
                    r2: 5.,
                },
            )
            .unwrap(),
        ]);
        let (mesh, grid) = build(&plate, 96);
        let expected = 6000. - std::f64::consts::PI * 25. * 5.;
        let volume = mesh.volume();
        // Edges are bevelled by about a cell.
        let tolerance = 0.03 * expected + 40. * grid.cell * grid.cell * 3.;
        assert!(
            (volume - expected).abs() < tolerance,
            "{volume} vs {expected}"
        );
        let bounds = mesh.bounds().unwrap();
        assert!((bounds.size()[0] - 40.).abs() < 2. * grid.cell);
        let read = Mesh::from_stl(&mesh.stl()).unwrap();
        assert_eq!(read.triangles.len(), mesh.triangles.len());
        assert!((read.volume() - volume).abs() < 1e-3 * volume);
    }

    #[test]
    fn spheres_and_revolved_profiles_are_closed() {
        let (sphere, _) = build(&Shape::Sphere(10.), 64);
        let expected = 4. / 3. * std::f64::consts::PI * 1000.;
        assert!((sphere.volume() - expected).abs() < 0.03 * expected);
        // A ring: a circle of radius 2 revolved at radius 6, volume 2π²Rr².
        let ring = Shape::Revolve(Box::new(
            Shape::transformed(Affine::translate([6., 0., 0.]), Shape::Circle(2.)).unwrap(),
        ));
        let (torus, _) = build(&ring, 64);
        let expected = 2. * std::f64::consts::PI.powi(2) * 6. * 4.;
        assert!(
            (torus.volume() - expected).abs() < 0.05 * expected,
            "{}",
            torus.volume()
        );
        let ascii = "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid t\n";
        assert_eq!(Mesh::from_stl(ascii.as_bytes()).unwrap().triangles.len(), 1);
    }
}
