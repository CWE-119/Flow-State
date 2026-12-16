//! Bounded CPU canvas rendering and embedded image decoding; no network or GUI state.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use eframe::egui::ColorImage;
use flowstate_domain::Stroke;
use image::{DynamicImage, ImageFormat, ImageReader};
use std::{
    io::{Cursor, Read},
    path::Path,
};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_DIMENSION: u32 = 4096;
const MAX_PIXELS: u64 = 16 * 1024 * 1024;

/// Render ink and destination-out erasers in document order. Legacy import normalizes its layer order.
pub fn raster_strokes(
    strokes: &[Stroke],
    width: u32,
    height: u32,
    zoom: f32,
    pan: [f32; 2],
) -> Result<ColorImage> {
    ensure!(
        (1..=MAX_DIMENSION).contains(&width) && (1..=MAX_DIMENSION).contains(&height),
        "Canvas raster must be 1–4096 pixels per side"
    );
    ensure!(
        zoom.is_finite()
            && (0.01..=64.).contains(&zoom)
            && pan.iter().all(|p| p.is_finite() && p.abs() <= 1_000_000.),
        "Invalid canvas viewport"
    );
    ensure!(
        strokes.len() <= 10_000 && strokes.iter().map(|s| s.points.len()).sum::<usize>() <= 100_000,
        "Canvas contains too many stroke points"
    );
    let mut pixmap =
        tiny_skia::Pixmap::new(width, height).context("Could not allocate canvas raster")?;
    let transform = tiny_skia::Transform::from_row(zoom, 0., 0., zoom, pan[0], pan[1]);
    for stroke in strokes {
        ensure!(
            stroke.width.is_finite()
                && (0.1..=100.).contains(&stroke.width)
                && stroke
                    .points
                    .iter()
                    .flatten()
                    .all(|p| p.is_finite() && p.abs() <= 100_000.),
            "Invalid canvas stroke geometry"
        );
        if stroke.points.is_empty() {
            continue;
        }
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(stroke.color[0], stroke.color[1], stroke.color[2], 255);
        paint.anti_alias = true;
        if stroke.erase {
            paint.blend_mode = tiny_skia::BlendMode::DestinationOut;
        }
        if stroke.points.len() == 1 {
            let [x, y] = stroke.points[0];
            if let Some(path) = tiny_skia::PathBuilder::from_circle(x, y, stroke.width / 2.) {
                pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, transform, None);
            }
            continue;
        }
        let mut path = tiny_skia::PathBuilder::new();
        path.move_to(stroke.points[0][0], stroke.points[0][1]);
        use flowstate_domain::canvas::InkSegment;
        for segment in stroke.segments() {
            match segment {
                InkSegment::Line([x, y]) => path.line_to(x, y),
                InkSegment::Quad([a, b], [x, y]) => path.quad_to(a, b, x, y),
                InkSegment::Cubic([a, b], [c, d], [x, y]) => path.cubic_to(a, b, c, d, x, y),
            }
        }
        if let Some(path) = path.finish() {
            pixmap.stroke_path(
                &path,
                &paint,
                &tiny_skia::Stroke {
                    width: stroke.width,
                    line_cap: tiny_skia::LineCap::Round,
                    line_join: tiny_skia::LineJoin::Round,
                    ..Default::default()
                },
                transform,
                None,
            );
        }
    }
    Ok(ColorImage::from_rgba_premultiplied(
        [width as usize, height as usize],
        pixmap.data(),
    ))
}

fn read_image(bytes: &[u8], declared: Option<ImageFormat>) -> Result<DynamicImage> {
    ensure!(bytes.len() <= MAX_BYTES, "Image exceeds 16 MiB");
    let format = image::guess_format(bytes).context("Unknown image format")?;
    ensure!(
        matches!(format, ImageFormat::Png | ImageFormat::Jpeg),
        "Only PNG and JPEG images are supported"
    );
    ensure!(
        declared.is_none_or(|expected| expected == format),
        "Embedded image type does not match its data"
    );
    let reader = || {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_DIMENSION);
        limits.max_image_height = Some(MAX_DIMENSION);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        reader
    };
    let (width, height) = reader()
        .into_dimensions()
        .context("Could not read image dimensions")?;
    ensure!(
        width > 0
            && height > 0
            && width <= MAX_DIMENSION
            && height <= MAX_DIMENSION
            && u64::from(width) * u64::from(height) <= MAX_PIXELS,
        "Image exceeds 4096 pixels per side or 16 megapixels"
    );
    reader()
        .decode()
        .context("Could not decode image within the memory limit")
}
fn color_image(image: DynamicImage) -> ColorImage {
    let rgba = image.into_rgba8();
    ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    )
}

pub fn decode_image_bytes(bytes: &[u8]) -> Result<ColorImage> {
    Ok(color_image(read_image(bytes, None)?))
}

/// Decode only embedded data URLs. External URLs remain preserved in documents but are never fetched.
pub fn decode_image(source: &str) -> Result<ColorImage> {
    ensure!(source.len() <= MAX_BYTES, "Embedded image exceeds 16 MiB");
    let (header, encoded) = source
        .split_once(',')
        .context("Image is not an embedded PNG/JPEG data URL")?;
    let format = match header {
        "data:image/png;base64" => ImageFormat::Png,
        "data:image/jpeg;base64" => ImageFormat::Jpeg,
        _ => anyhow::bail!(
            "Only embedded PNG/JPEG images are displayed; external image links are preserved without fetching"
        ),
    };
    let bytes = STANDARD.decode(encoded).context("Invalid image base64")?;
    Ok(color_image(read_image(&bytes, Some(format))?))
}

/// Read a local image with bounded I/O and decode allocation, then embed a normalized PNG.
pub fn import_image(path: &Path) -> Result<(String, ColorImage)> {
    let file = std::fs::File::open(path).context("Could not open image")?;
    ensure!(
        file.metadata()?.len() <= MAX_BYTES as u64,
        "Image exceeds 16 MiB"
    );
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    let image = read_image(&bytes, None)?;
    let image = if image.width() > 2048 || image.height() > 2048 {
        image.thumbnail(2048, 2048)
    } else {
        image
    };
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .context("Could not encode image")?;
    let source = format!(
        "data:image/png;base64,{}",
        STANDARD.encode(png.into_inner())
    );
    ensure!(source.len() <= MAX_BYTES, "Normalized image exceeds 16 MiB");
    Ok((source, color_image(image)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png(width: u32, height: u32) -> Vec<u8> {
        let pixels = image::RgbaImage::from_pixel(width, height, image::Rgba([255, 0, 0, 128]));
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(pixels)
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }
    #[test]
    fn eraser_removes_alpha_instead_of_painting_background() {
        let strokes = [
            Stroke {
                points: vec![[4., 16.], [28., 16.]],
                color: [255, 0, 0],
                width: 8.,
                erase: false,
            },
            Stroke {
                points: vec![[16., 4.], [16., 28.]],
                color: [0, 0, 0],
                width: 8.,
                erase: true,
            },
        ];
        let rendered = raster_strokes(&strokes, 32, 32, 1., [0., 0.]).unwrap();
        assert_eq!(rendered.pixels[16 * 32 + 16].a(), 0);
        assert_eq!(rendered.pixels[16 * 32 + 6].a(), 255);
        assert_eq!(rendered.pixels[0].a(), 0);
        let mut redrawn = strokes.to_vec();
        redrawn.push(Stroke {
            points: vec![[4., 16.], [28., 16.]],
            color: [0, 0, 255],
            width: 4.,
            erase: false,
        });
        let redrawn = raster_strokes(&redrawn, 32, 32, 1., [0., 0.]).unwrap();
        assert_eq!(redrawn.pixels[16 * 32 + 16].a(), 255);
        assert_eq!(redrawn.pixels[16 * 32 + 16].b(), 255);
        assert!(raster_strokes(&strokes, 4097, 1, 1., [0., 0.]).is_err());
        assert!(raster_strokes(&strokes, 32, 32, f32::NAN, [0., 0.]).is_err());
    }
    #[test]
    fn embedded_images_preserve_alpha_and_reject_external_or_oversized_input() {
        let source = format!("data:image/png;base64,{}", STANDARD.encode(png(2, 2)));
        let decoded = decode_image(&source).unwrap();
        assert_eq!(decoded.size, [2, 2]);
        assert_eq!(decoded.pixels[0].a(), 128);
        assert!(decode_image("https://example.com/image.png").is_err());
        assert!(decode_image("data:image/png;base64,bad$").is_err());
        assert!(decode_image(&source.replace("image/png", "image/jpeg")).is_err());
        let oversized = format!("data:image/png;base64,{}", STANDARD.encode(png(4097, 1)));
        assert!(decode_image(&oversized).is_err());
    }
    #[test]
    fn local_import_normalizes_to_portable_png() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.png");
        std::fs::write(&path, png(8, 4)).unwrap();
        let (source, preview) = import_image(&path).unwrap();
        assert!(source.starts_with("data:image/png;base64,"));
        assert_eq!(preview.size, [8, 4]);
        assert_eq!(decode_image(&source).unwrap().pixels, preview.pixels);
    }
}
