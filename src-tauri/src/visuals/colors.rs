use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};

use crate::models::TrackInfo;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorPalette {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub accent: [f32; 3],
    pub glow: [f32; 3],
    pub hexes: Vec<String>,
}

impl Default for ColorPalette {
    fn default() -> Self {
        // Default Sonido signature palette (magenta, violet, cyan, indigo)
        let primary = [0.91, 0.36, 1.0];
        let secondary = [0.36, 0.88, 1.0];
        let accent = [0.49, 0.36, 1.0];
        let glow = [0.68, 0.32, 0.98];
        Self {
            primary,
            secondary,
            accent,
            glow,
            hexes: vec![
                rgb_to_hex(primary),
                rgb_to_hex(secondary),
                rgb_to_hex(accent),
                rgb_to_hex(glow),
            ],
        }
    }
}

fn rgb_to_hex(c: [f32; 3]) -> String {
    let r = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn rgb_saturation(r: f32, g: f32, b: f32) -> f32 {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max <= 1e-4 {
        0.0
    } else {
        (max - min) / max
    }
}

fn boost_vibrance(rgb: [f32; 3]) -> [f32; 3] {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let luma = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];

    // If cover is nearly grayscale (e.g. monochrome art), give it a cool-silver/violet tint
    if max - min < 0.08 {
        let lift = luma.clamp(0.35, 0.85);
        return [lift * 0.88, lift * 0.85, (lift * 1.12).min(1.0)];
    }

    // Lift dark saturated colors slightly so edge glow remains visible against dark wallpapers
    let scale = if max < 0.45 { 0.72 / max.max(0.1) } else { 1.0 };
    [
        (rgb[0] * scale).clamp(0.0, 1.0),
        (rgb[1] * scale).clamp(0.0, 1.0),
        (rgb[2] * scale).clamp(0.0, 1.0),
    ]
}

fn color_distance_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    dr * dr + dg * dg + db * db
}

pub fn extract_palette_from_bytes(bytes: &[u8]) -> Result<ColorPalette, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("Failed decoding cover image: {e}"))?;
    let small = img.resize_exact(32, 32, FilterType::Nearest).to_rgb8();

    // Quantize into coarse 16x16x16 color buckets weighted by saturation & mid-brightness
    let mut buckets: HashMap<(u8, u8, u8), (f32, f32, f32, f32)> = HashMap::new();
    for px in small.pixels() {
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        if luma < 0.05 || luma > 0.96 {
            continue;
        }
        let sat = rgb_saturation(r, g, b);
        let weight = 0.25 + sat * 2.8;
        let key = (px[0] >> 4, px[1] >> 4, px[2] >> 4);
        let entry = buckets.entry(key).or_insert((0.0, 0.0, 0.0, 0.0));
        entry.0 += r * weight;
        entry.1 += g * weight;
        entry.2 += b * weight;
        entry.3 += weight;
    }

    if buckets.is_empty() {
        return Ok(ColorPalette::default());
    }

    let mut candidates: Vec<(f32, [f32; 3])> = buckets
        .into_values()
        .map(|(sr, sg, sb, w)| (w, boost_vibrance([sr / w, sg / w, sb / w])))
        .collect();
    candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut chosen: Vec<[f32; 3]> = Vec::with_capacity(4);
    for (_, color) in &candidates {
        if chosen.is_empty()
            || chosen
                .iter()
                .all(|existing| color_distance_sq(*existing, *color) > 0.045)
        {
            chosen.push(*color);
            if chosen.len() == 4 {
                break;
            }
        }
    }

    while chosen.len() < 4 {
        let idx = chosen.len() - 1;
        let base = chosen[idx];
        // Slight hue/brightness shift when cover is monochromatic
        let shifted = [
            (base[0] * 0.85 + 0.12).min(1.0),
            (base[1] * 0.8 + 0.08).min(1.0),
            (base[2] * 1.15).min(1.0),
        ];
        chosen.push(shifted);
    }

    Ok(ColorPalette {
        primary: chosen[0],
        secondary: chosen[1],
        accent: chosen[2],
        glow: chosen[3],
        hexes: chosen.iter().copied().map(rgb_to_hex).collect(),
    })
}

pub fn decode_data_url_bytes(data_url: &str) -> Option<Vec<u8>> {
    let comma = data_url.find(',')?;
    let payload = &data_url[comma + 1..];
    BASE64.decode(payload).ok()
}

pub struct PaletteCache {
    by_track_id: Mutex<HashMap<String, ColorPalette>>,
}

impl PaletteCache {
    pub fn new() -> Self {
        Self {
            by_track_id: Mutex::new(HashMap::new()),
        }
    }

    pub async fn palette_for_track(
        &self,
        client: &reqwest::Client,
        track: &TrackInfo,
    ) -> ColorPalette {
        if let Ok(guard) = self.by_track_id.lock() {
            if let Some(cached) = guard.get(&track.id) {
                return cached.clone();
            }
        }

        let mut palette = None;

        if let Some(ref data_url) = track.cover_data_url {
            if let Some(bytes) = decode_data_url_bytes(data_url) {
                if let Ok(p) = extract_palette_from_bytes(&bytes) {
                    palette = Some(p);
                }
            }
        } else if let Some(ref cover_url) = track.cover_url {
            if let Ok(resp) = client
                .get(cover_url)
                .timeout(Duration::from_secs(4))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(bytes) = resp.bytes().await {
                        if let Ok(p) = extract_palette_from_bytes(&bytes) {
                            palette = Some(p);
                        }
                    }
                }
            }
        }

        let resolved = palette.unwrap_or_default();
        if let Ok(mut guard) = self.by_track_id.lock() {
            if guard.len() > 128 {
                guard.clear();
            }
            guard.insert(track.id.clone(), resolved.clone());
        }
        resolved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    #[test]
    fn extracts_dominant_colors_from_generated_image() {
        let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(32, 32);
        for (x, _y, px) in img.enumerate_pixels_mut() {
            if x < 16 {
                *px = Rgb([235, 40, 120]); // vibrant pink-red
            } else {
                *px = Rgb([30, 190, 245]); // vibrant cyan
            }
        }
        let mut png_bytes = Vec::new();
        img.write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .unwrap();

        let palette = extract_palette_from_bytes(&png_bytes).unwrap();
        assert_eq!(palette.hexes.len(), 4);
        // Should pick one strong red/pink and one strong cyan/blue in top two
        let has_red = palette.primary[0] > 0.6 || palette.secondary[0] > 0.6;
        let has_cyan = palette.primary[2] > 0.6 || palette.secondary[2] > 0.6;
        assert!(has_red && has_cyan, "Unexpected palette: {:?}", palette.hexes);
    }
}
