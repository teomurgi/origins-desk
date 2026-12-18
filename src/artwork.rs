use anyhow::{Context, Result, ensure};
use iced::futures::{SinkExt, Stream};
use image::{
    DynamicImage, ImageOutputFormat, RgbImage, Rgba, RgbaImage,
    imageops::{self, FilterType},
};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{BufWriter, Cursor},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{Semaphore, mpsc};
use ureq::tls::{TlsConfig, TlsProvider};

const CDN_BASE: &str = "https://cdn.origins-tcg.com/images";
const BLACK_KNIGHT_KEY: &str = "C00006_MB";
const BLACK_KNIGHT_FALLBACK: &str = "https://originsmeta.com/cards/black-knight.webp";
const WORKERS: usize = 5;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone)]
pub enum Event {
    Ready {
        key: String,
        art: PathBuf,
        portrait: PathBuf,
    },
    Failed,
    Done,
}

pub struct Files {
    pub window: PathBuf,
    pub portrait: PathBuf,
}

pub fn is_art_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    bytes.len() == 9
        && bytes[0] == b'C'
        && bytes[1..6].iter().all(u8::is_ascii_digit)
        && bytes[6] == b'_'
        && bytes[7..9].iter().all(u8::is_ascii_uppercase)
}

pub fn sync(cache: PathBuf, keys: Vec<String>) -> impl Stream<Item = Event> {
    iced::stream::channel(16, move |mut out| async move {
        if let Err(err) = fs::create_dir_all(&cache) {
            eprintln!("Artwork cache {}: {err:#}", cache.display());
            let _ = out.send(Event::Done).await;
            return;
        }
        let agent = Arc::new(http_agent(REQUEST_TIMEOUT));
        let cache = Arc::new(cache);
        let semaphore = Arc::new(Semaphore::new(WORKERS));
        let (tx, mut rx) = mpsc::channel(WORKERS * 2);

        tokio::spawn(async move {
            for key in keys {
                let Ok(permit) = semaphore.clone().acquire_owned().await else {
                    break;
                };
                let agent = agent.clone();
                let cache = cache.clone();
                let tx = tx.clone();
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    let event = match prepare(&agent, &cache, &key) {
                        Ok(files) => Event::Ready {
                            key,
                            art: files.window,
                            portrait: files.portrait,
                        },
                        Err(err) => {
                            eprintln!("Artwork {key}: {err:#}");
                            Event::Failed
                        }
                    };
                    let _ = tx.blocking_send(event);
                });
            }
        });

        while let Some(event) = rx.recv().await {
            if out.send(event).await.is_err() {
                return;
            }
        }
        let _ = out.send(Event::Done).await;
    })
}

pub(crate) fn http_agent(timeout: Duration) -> ureq::Agent {
    // Use ring instead of aws-lc-rs so release builds need no CMake or NASM.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(provider)
        .build();
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .tls_config(tls)
        .build()
        .into()
}

fn fetch_webp(agent: &ureq::Agent, url: &str) -> Result<DynamicImage> {
    let mut response = agent
        .get(url)
        .call()
        .with_context(|| format!("Cannot fetch {url}"))?;
    let bytes = response
        .body_mut()
        .read_to_vec()
        .with_context(|| format!("Cannot read {url}"))?;
    decode_webp(&bytes).with_context(|| format!("Cannot decode {url}"))
}

fn decode_webp(bytes: &[u8]) -> Result<DynamicImage> {
    let mut decoder =
        image_webp::WebPDecoder::new(Cursor::new(bytes)).context("Invalid WebP header")?;
    let (w, h) = decoder.dimensions();
    let has_alpha = decoder.has_alpha();
    let size = decoder
        .output_buffer_size()
        .context("WebP dimensions overflow")?;
    let mut buf = vec![0u8; size];
    decoder
        .read_image(&mut buf)
        .context("WebP decode failed")?;
    if has_alpha {
        RgbaImage::from_raw(w, h, buf)
            .map(DynamicImage::ImageRgba8)
            .context("Invalid RGBA WebP buffer")
    } else {
        RgbImage::from_raw(w, h, buf)
            .map(DynamicImage::ImageRgb8)
            .context("Invalid RGB WebP buffer")
    }
}

fn is_flat(image: &DynamicImage) -> bool {
    match image {
        DynamicImage::ImageRgb8(rgb) => channel_spread(rgb.as_raw(), 3) <= 12,
        DynamicImage::ImageRgba8(rgba) => channel_spread(rgba.as_raw(), 4) <= 12,
        other => {
            let rgba = other.to_rgba8();
            channel_spread(rgba.as_raw(), 4) <= 12
        }
    }
}

fn channel_spread(raw: &[u8], channels: usize) -> u8 {
    if raw.len() < channels {
        return 0;
    }
    let mut mins = [u8::MAX; 4];
    let mut maxs = [0u8; 4];
    for pixel in raw.chunks_exact(channels) {
        for c in 0..channels {
            mins[c] = mins[c].min(pixel[c]);
            maxs[c] = maxs[c].max(pixel[c]);
        }
    }
    (0..channels).map(|c| maxs[c] - mins[c]).max().unwrap_or(0)
}

fn thumbnail_dimensions(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w <= max_w && h <= max_h {
        return (w, h);
    }
    let scale = (max_w as f64 / w as f64).min(max_h as f64 / h as f64);
    let nw = ((w as f64 * scale).round() as u32).max(1);
    let nh = ((h as f64 * scale).round() as u32).max(1);
    (nw, nh)
}

fn thumbnail_rgb(img: RgbImage, max_w: u32, max_h: u32) -> RgbImage {
    let (nw, nh) = thumbnail_dimensions(img.width(), img.height(), max_w, max_h);
    if (nw, nh) == img.dimensions() {
        img
    } else {
        imageops::resize(&img, nw, nh, FilterType::Lanczos3)
    }
}

fn thumbnail_rgba(img: RgbaImage, max_w: u32, max_h: u32) -> RgbaImage {
    let (nw, nh) = thumbnail_dimensions(img.width(), img.height(), max_w, max_h);
    if (nw, nh) == img.dimensions() {
        img
    } else {
        imageops::resize(&img, nw, nh, FilterType::Lanczos3)
    }
}

fn cutout(source: DynamicImage) -> RgbaImage {
    if let DynamicImage::ImageRgba8(rgba) = source {
        return rgba;
    }
    // The game's public renders have a flat grey surround. Remove only the
    // connected outside area, leaving matching greys inside the illustration.
    let card = thumbnail_rgb(source.into_rgb8(), 800, 800);
    let (w, h) = card.dimensions();
    if w == 0 || h == 0 {
        return RgbaImage::new(w, h);
    }
    let bg = card.get_pixel(0, 0).0;
    let total = (w as usize) * (h as usize);
    let mut barrier = vec![false; total];
    for y in 0..h {
        for x in 0..w {
            let p = card.get_pixel(x, y).0;
            let dr = p[0].abs_diff(bg[0]) as u32;
            let dg = p[1].abs_diff(bg[1]) as u32;
            let db = p[2].abs_diff(bg[2]) as u32;
            // ITU-R 601-2 luma, matching Pillow's RGB -> L conversion.
            let luma = (dr * 19_595 + dg * 38_470 + db * 7_471 + 32_768) >> 16;
            barrier[(y * w + x) as usize] = luma > 12;
        }
    }

    let mut outside = vec![false; total];
    let mut queue = VecDeque::new();
    if !barrier[0] {
        outside[0] = true;
        queue.push_back((0u32, 0u32));
    }
    while let Some((x, y)) = queue.pop_front() {
        let neighbors = [
            x.checked_sub(1).map(|nx| (nx, y)),
            (x + 1 < w).then_some((x + 1, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            (y + 1 < h).then_some((x, y + 1)),
        ];
        for (nx, ny) in neighbors.into_iter().flatten() {
            let idx = (ny * w + nx) as usize;
            if !outside[idx] && !barrier[idx] {
                outside[idx] = true;
                queue.push_back((nx, ny));
            }
        }
    }

    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let p = card.get_pixel(x, y).0;
            let alpha = if outside[(y * w + x) as usize] {
                0
            } else {
                255
            };
            out.put_pixel(x, y, Rgba([p[0], p[1], p[2], alpha]));
        }
    }
    out
}

fn alpha_bbox(img: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = img.dimensions();
    let (mut min_x, mut min_y) = (w, h);
    let (mut max_x, mut max_y) = (0, 0);
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x, y).0[3] > 0 {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    found.then_some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
}

fn full_card(source: DynamicImage) -> Result<RgbaImage> {
    let card = cutout(source);
    let (x, y, w, h) = alpha_bbox(&card).context("Empty card render")?;
    let cropped = imageops::crop_imm(&card, x, y, w, h).to_image();
    Ok(thumbnail_rgba(cropped, 512, 512))
}

fn crop_fraction(img: &RgbaImage, left: f64, top: f64, right: f64, bottom: f64) -> RgbaImage {
    let (w, h) = img.dimensions();
    let x0 = ((w as f64 * left).round() as u32).min(w.saturating_sub(1));
    let y0 = ((h as f64 * top).round() as u32).min(h.saturating_sub(1));
    let x1 = ((w as f64 * right).round() as u32).clamp(x0 + 1, w);
    let y1 = ((h as f64 * bottom).round() as u32).clamp(y0 + 1, h);
    imageops::crop_imm(img, x0, y0, x1 - x0, y1 - y0).to_image()
}

fn fit(img: &RgbaImage, tw: u32, th: u32, cx: f64, cy: f64) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return RgbaImage::new(tw, th);
    }
    let (x, y, cw, ch) = if (w as u64) * (th as u64) > (tw as u64) * (h as u64) {
        let cw = ((h as f64 * tw as f64 / th as f64).round() as u32).clamp(1, w);
        let x = (((w - cw) as f64 * cx).round() as u32).min(w - cw);
        (x, 0, cw, h)
    } else {
        let ch = ((w as f64 * th as f64 / tw as f64).round() as u32).clamp(1, h);
        let y = (((h - ch) as f64 * cy).round() as u32).min(h - ch);
        (0, y, w, ch)
    };
    let cropped = imageops::crop_imm(img, x, y, cw, ch).to_image();
    imageops::resize(&cropped, tw, th, FilterType::Lanczos3)
}

fn portrait(card: &RgbaImage) -> RgbaImage {
    let art = crop_fraction(card, 0.09, 0.07, 0.91, 0.58);
    let mut out = fit(&art, 96, 96, 0.5, 0.5);
    let radius = 16.0f32;
    let size = 96.0f32;
    for y in 0..96 {
        for x in 0..96 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = (radius - px).max(px - (size - radius)).max(0.0);
            let dy = (radius - py).max(py - (size - radius)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt();
            let mask = ((radius - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            let pixel = out.get_pixel_mut(x, y);
            pixel.0[3] = pixel.0[3].min(mask);
        }
    }
    out
}

fn window(card: &RgbaImage) -> RgbaImage {
    // Frame the upper part of the original illustration so faces stay visible.
    let art = crop_fraction(card, 0.09, 0.065, 0.91, 0.55);
    fit(&art, 362, 216, 0.5, 0.25)
}

fn fetch_card(agent: &ureq::Agent, key: &str) -> Result<RgbaImage> {
    let url = format!("{CDN_BASE}/{key}_V00000.webp");
    let mut source = fetch_webp(agent, &url)?;
    if key == BLACK_KNIGHT_KEY && is_flat(&source) {
        source = fetch_webp(agent, BLACK_KNIGHT_FALLBACK)?;
    }
    full_card(source)
}

fn save_png(path: &Path, image: &RgbaImage) -> Result<()> {
    let temp = path.with_extension("tmp");
    let write = (|| -> Result<()> {
        let file = File::create(&temp)
            .with_context(|| format!("Cannot create {}", temp.display()))?;
        let mut writer = BufWriter::new(file);
        DynamicImage::ImageRgba8(image.clone())
            .write_to(&mut writer, ImageOutputFormat::Png)
            .with_context(|| format!("Cannot encode {}", path.display()))?;
        Ok(())
    })();
    if let Err(err) = write {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    fs::rename(&temp, path).with_context(|| format!("Cannot save {}", path.display()))?;
    Ok(())
}

pub fn prepare(agent: &ureq::Agent, cache: &Path, key: &str) -> Result<Files> {
    ensure!(is_art_key(key), "Unsupported card key {key}");
    let full = cache.join(format!("{key}.png"));
    let small = cache.join(format!("{key}-portrait.png"));
    let art = cache.join(format!("{key}-window.png"));
    if full.is_file() && small.is_file() && art.is_file() {
        return Ok(Files {
            window: art,
            portrait: small,
        });
    }
    let card = if full.is_file() {
        image::io::Reader::open(&full)
            .with_context(|| format!("Cannot open {}", full.display()))?
            .decode()
            .with_context(|| format!("Cannot decode {}", full.display()))?
            .to_rgba8()
    } else {
        fetch_card(agent, key)?
    };
    if !full.is_file() {
        save_png(&full, &card)?;
    }
    if !small.is_file() {
        save_png(&small, &portrait(&card))?;
    }
    if !art.is_file() {
        save_png(&art, &window(&card))?;
    }
    Ok(Files {
        window: art,
        portrait: small,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn validates_catalog_art_keys() {
        assert!(is_art_key("C00001_AB"));
        assert!(is_art_key("C00006_MB"));
        assert!(!is_art_key("C0001_AB"));
        assert!(!is_art_key("C00001_ab"));
        assert!(!is_art_key("../C00001_AB"));
    }

    #[test]
    fn cutout_removes_outer_grey_surround_but_keeps_inner_grey() {
        let mut rgb = RgbImage::from_pixel(60, 80, Rgb([128, 128, 128]));
        for y in 10..70 {
            for x in 10..50 {
                rgb.put_pixel(x, y, Rgb([220, 40, 30]));
            }
        }
        // Matching grey inside the card border must remain opaque.
        for y in 25..45 {
            for x in 20..40 {
                rgb.put_pixel(x, y, Rgb([128, 128, 128]));
            }
        }
        let card = full_card(DynamicImage::ImageRgb8(rgb)).unwrap();
        assert_eq!(card.dimensions(), (40, 60));
        assert_eq!(card.get_pixel(0, 0).0[3], 255);
        assert_eq!(card.get_pixel(20, 25).0, [128, 128, 128, 255]);
    }

    #[test]
    fn generates_expected_portrait_and_window_dimensions() {
        let mut card = RgbaImage::from_pixel(400, 560, Rgba([20, 30, 40, 255]));
        // Upper band is bright red; lower band is blue so upper-biased window crop keeps red.
        for y in 36..180 {
            for x in 36..364 {
                card.put_pixel(x, y, Rgba([220, 40, 40, 255]));
            }
        }
        for y in 180..310 {
            for x in 36..364 {
                card.put_pixel(x, y, Rgba([40, 40, 220, 255]));
            }
        }
        let p = portrait(&card);
        assert_eq!(p.dimensions(), (96, 96));
        assert_eq!(p.get_pixel(0, 0).0[3], 0);
        assert_eq!(p.get_pixel(95, 95).0[3], 0);
        assert_eq!(p.get_pixel(48, 48).0[3], 255);

        let w = window(&card);
        assert_eq!(w.dimensions(), (362, 216));
        assert!(w.get_pixel(181, 40).0[0] > 180);
    }

    #[test]
    fn detects_flat_images() {
        let flat = DynamicImage::ImageRgb8(RgbImage::from_pixel(16, 16, Rgb([100, 100, 100])));
        assert!(is_flat(&flat));
        let mut varied = RgbImage::from_pixel(16, 16, Rgb([100, 100, 100]));
        varied.put_pixel(8, 8, Rgb([150, 100, 100]));
        assert!(!is_flat(&DynamicImage::ImageRgb8(varied)));
    }

    #[test]
    fn decodes_webp_with_alpha() {
        let rgba = RgbaImage::from_pixel(8, 8, Rgba([10, 200, 30, 128]));
        let mut encoded = Vec::new();
        image_webp::WebPEncoder::new(&mut encoded)
            .encode(rgba.as_raw(), 8, 8, image_webp::ColorType::Rgba8)
            .unwrap();
        let decoded = decode_webp(&encoded).unwrap();
        assert_eq!(decoded.to_rgba8().get_pixel(4, 4).0, [10, 200, 30, 128]);
    }

    #[test]
    fn prepares_missing_derivatives_from_cached_full_png() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("origins-desk-art-test-{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        let key = "C00001_AB";
        let full = dir.join(format!("{key}.png"));
        let source = RgbaImage::from_pixel(300, 420, Rgba([90, 140, 200, 255]));
        save_png(&full, &source).unwrap();

        let agent = http_agent(REQUEST_TIMEOUT);
        let files = prepare(&agent, &dir, key).unwrap();
        assert!(files.window.is_file());
        assert!(files.portrait.is_file());
        assert_eq!(image::image_dimensions(&files.window).unwrap(), (362, 216));
        assert_eq!(image::image_dimensions(&files.portrait).unwrap(), (96, 96));

        let _ = fs::remove_dir_all(&dir);
    }
}
