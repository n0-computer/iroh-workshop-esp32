//! The color wheel for the step 6 color picker: hue around the circle,
//! saturation from the white center out, and brightness on a separate slider.
//! Hue from 0 to 360, saturation and brightness from 0 to 1.

use wasm_bindgen::prelude::*;

/// A color as hue, saturation and brightness (value).
#[wasm_bindgen]
#[derive(Clone, Copy, Debug)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

/// A color, 0 to 255 per channel.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[wasm_bindgen]
impl Rgb {
    /// As CSS hex, e.g. `#ff8800`.
    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

fn to_u8(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The RGB color for a hue, saturation and brightness.
#[wasm_bindgen]
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Rgb {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    Rgb {
        r: to_u8(r + m),
        g: to_u8(g + m),
        b: to_u8(b + m),
    }
}

/// Hue, saturation and brightness for an RGB color, e.g. to place the
/// device's current color on the wheel.
#[wasm_bindgen]
pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> Hsv {
    let [r, g, b] = [r, g, b].map(|c| c as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    Hsv { h, s, v: max }
}

/// The wheel at full brightness, as `size` × `size` RGBA pixels for a canvas,
/// transparent outside the circle. Red is on the right, and the hue goes
/// counterclockwise from there.
#[wasm_bindgen]
pub fn color_wheel(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let radius = size as f32 / 2.0;
    for row in 0..size {
        let y = radius - (row as f32 + 0.5);
        for col in 0..size {
            let x = col as f32 + 0.5 - radius;
            let s = (x * x + y * y).sqrt() / radius;
            if s > 1.0 {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let h = y.atan2(x).to_degrees();
            let c = hsv_to_rgb(h, s, 1.0);
            // Anti-alias the edge over about one pixel.
            let alpha = ((1.0 - s) * radius).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[c.r, c.g, c.b, to_u8(alpha)]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        for (r, g, b) in [(0, 0, 0), (255, 255, 255), (255, 136, 0), (12, 200, 99), (80, 0, 255)] {
            let hsv = rgb_to_hsv(r, g, b);
            let rgb = hsv_to_rgb(hsv.h, hsv.s, hsv.v);
            assert_eq!((rgb.r, rgb.g, rgb.b), (r, g, b));
        }
    }

    #[test]
    fn primaries() {
        let red = hsv_to_rgb(0.0, 1.0, 1.0);
        assert_eq!((red.r, red.g, red.b), (255, 0, 0));
        let green = hsv_to_rgb(120.0, 1.0, 1.0);
        assert_eq!((green.r, green.g, green.b), (0, 255, 0));
        let blue = hsv_to_rgb(240.0, 1.0, 1.0);
        assert_eq!((blue.r, blue.g, blue.b), (0, 0, 255));
    }
}
