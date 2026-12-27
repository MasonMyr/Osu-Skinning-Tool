use image::{imageops, Rgba, Rgba32FImage, RgbaImage};
use serde::{Deserialize, Serialize};

/// Placement of the user's picture, in SD pixels of the element.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub w: u32,
    pub h: u32,
    /// Offset of the picture centre from the canvas centre.
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub angle: f32,
    pub keep_base: bool,
    /// Extra horizontal scale.
    pub stretch: f32,
    /// Fractions cut off the picture: left, top, right, bottom.
    pub crop: [f32; 4],
    /// Hue shift in degrees, saturation and brightness multipliers.
    pub colour: [f32; 3],
}

impl Default for Layer {
    fn default() -> Self {
        Layer { w: 1, h: 1, x: 0.0, y: 0.0, scale: 1.0, angle: 0.0, keep_base: false, stretch: 1.0, crop: [0.0; 4], colour: PLAIN }
    }
}

pub const PLAIN: [f32; 3] = [0.0, 1.0, 1.0];

impl Layer {
    /// Picture centred and fitted inside a `w`×`h` canvas.
    pub fn fit(w: u32, h: u32, src: (u32, u32)) -> Self {
        let mut l = Layer { w, h, ..Default::default() };
        l.scale = l.fit_scale(src, false);
        l
    }

    /// Size of the cropped and stretched picture at scale 1.
    pub fn size_of(&self, src: (u32, u32)) -> (f32, f32) {
        let [left, top, right, bottom] = self.crop;
        ((src.0 as f32 * (1.0 - left - right)).max(1.0) * self.stretch, (src.1 as f32 * (1.0 - top - bottom)).max(1.0))
    }

    /// Scale that fits the picture inside the canvas, or covers it.
    pub fn fit_scale(&self, src: (u32, u32), cover: bool) -> f32 {
        let (sw, sh) = self.size_of(src);
        let (a, b) = (self.w as f32 / sw, self.h as f32 / sh);
        if cover { a.max(b) } else { a.min(b) }
    }
}

/// Shifts hue and scales saturation and brightness; transparency is kept.
pub fn recolour(img: &RgbaImage, [hue, saturation, brightness]: [f32; 3]) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let [r, g, b] = [0, 1, 2].map(|i| p.0[i] as f32 / 255.0);
        let max = r.max(g).max(b);
        let delta = max - r.min(g).min(b);
        let h = if delta == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / delta).rem_euclid(6.0)
        } else if max == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        let h = (h + hue / 60.0).rem_euclid(6.0);
        let s = if max == 0.0 { 0.0 } else { (delta / max * saturation).clamp(0.0, 1.0) };
        let v = (max * brightness).clamp(0.0, 1.0);
        let channel = |offset: f32| {
            let k = (offset + h).rem_euclid(6.0);
            ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
        };
        [p.0[0], p.0[1], p.0[2]] = [channel(5.0), channel(3.0), channel(1.0)];
    }
    out
}

/// Drags corner `corner` (0 = top left, then clockwise) towards `to`, a point relative to the canvas
/// centre. Proportions are kept; the opposite corner stays put unless `from_centre`.
pub fn resize(l: Layer, src: (f32, f32), corner: usize, to: (f32, f32), from_centre: bool) -> Layer {
    let (sx, sy) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][corner];
    let (sin, cos) = l.angle.to_radians().sin_cos();
    let (hx, hy) = (sx * src.0 * l.scale / 2.0, sy * src.1 * l.scale / 2.0);
    let half = (hx * cos - hy * sin, hx * sin + hy * cos);
    let k = if from_centre { 0.0 } else { 1.0 };
    let anchor = (l.x - half.0 * k, l.y - half.1 * k);
    let diagonal = (half.0 * (1.0 + k), half.1 * (1.0 + k));
    let length = diagonal.0 * diagonal.0 + diagonal.1 * diagonal.1;
    let ratio = ((to.0 - anchor.0) * diagonal.0 + (to.1 - anchor.1) * diagonal.1) / length;
    let scale = (l.scale * ratio).clamp(0.001, 64.0);
    let ratio = scale / l.scale;
    Layer { scale, x: anchor.0 + half.0 * k * ratio, y: anchor.1 + half.1 * k * ratio, ..l }
}

/// Lanczos resize that weighs colour by opacity, so transparent pixels leave no dark fringe.
/// `sharpen` restores some edge contrast lost when enlarging; no filter can add real detail.
pub fn resample(img: &RgbaImage, w: u32, h: u32, sharpen: bool) -> RgbaImage {
    if img.dimensions() == (w, h) {
        return img.clone();
    }
    let linear = Rgba32FImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0.map(|c| c as f32 / 255.0);
        Rgba([r * a, g * a, b * a, a])
    });
    let mut out = imageops::resize(&linear, w, h, imageops::FilterType::Lanczos3);
    if sharpen {
        let soft = imageops::blur(&out, 1.0);
        for (p, s) in out.pixels_mut().zip(soft.pixels()) {
            for i in 0..4 {
                p.0[i] += 0.35 * (p.0[i] - s.0[i]);
            }
        }
    }
    RgbaImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = out.get_pixel(x, y).0;
        let a = a.clamp(0.0, 1.0);
        if a < 0.5 / 255.0 {
            return Rgba([0; 4]);
        }
        let byte = |c: f32| (c.clamp(0.0, a) / a * 255.0).round() as u8;
        Rgba([byte(r), byte(g), byte(b), (a * 255.0).round() as u8])
    })
}

fn premultiplied(img: &RgbaImage, x: i64, y: i64) -> [f32; 4] {
    if x < 0 || y < 0 || x >= img.width() as i64 || y >= img.height() as i64 {
        return [0.0; 4];
    }
    let p = img.get_pixel(x as u32, y as u32).0;
    let a = p[3] as f32 / 255.0;
    [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
}

/// Renders the element at `factor` times SD size (2 for `@2x`).
pub fn render(src: &RgbaImage, base: Option<&RgbaImage>, l: Layer, factor: u32) -> RgbaImage {
    let (w, h) = (l.w * factor, l.h * factor);
    let mut out = RgbaImage::new(w, h);
    if let Some(base) = base.filter(|_| l.keep_base) {
        let base = resample(base, w, h, false);
        imageops::overlay(&mut out, &base, 0, 0);
    }
    // Crop and colour, resize (good filtering), then rotate and place by bilinear sampling.
    let [left, top, right, bottom] = l.crop;
    let cut = |size: u32, from: f32, to: f32| {
        let start = ((size as f32 * from).round() as u32).min(size - 1);
        (start, ((size as f32 * (1.0 - from - to)).round() as u32).clamp(1, size - start))
    };
    let ((cx0, cw), (cy0, ch)) = (cut(src.width(), left, right), cut(src.height(), top, bottom));
    let mut piece = imageops::crop_imm(src, cx0, cy0, cw, ch).to_image();
    if l.colour != PLAIN {
        piece = recolour(&piece, l.colour);
    }
    let k = l.scale * factor as f32;
    // Beyond this size the rest of the enlargement happens while sampling, evenly in both directions.
    const LIMIT: f32 = 4096.0;
    let (full_w, full_h) = (cw as f32 * k * l.stretch, ch as f32 * k);
    let (sw, sh) = (full_w.round().clamp(1.0, LIMIT) as u32, full_h.round().clamp(1.0, LIMIT) as u32);
    let rest = |full: f32, now: u32| if full > LIMIT { full / now as f32 } else { 1.0 };
    let (rx, ry) = (rest(full_w, sw), rest(full_h, sh));
    let pic = resample(&piece, sw, sh, false);
    let (cx, cy) = (w as f32 / 2.0 + l.x * factor as f32, h as f32 / 2.0 + l.y * factor as f32);
    let (sin, cos) = l.angle.to_radians().sin_cos();
    for (px, py, dst) in out.enumerate_pixels_mut() {
        let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
        let u = (dx * cos + dy * sin) / rx + sw as f32 / 2.0 - 0.5;
        let v = (-dx * sin + dy * cos) / ry + sh as f32 / 2.0 - 0.5;
        if u <= -1.0 || v <= -1.0 || u >= sw as f32 || v >= sh as f32 {
            continue;
        }
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = (u - x0, v - y0);
        let mut s = [0.0f32; 4];
        for (ox, oy, weight) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let p = premultiplied(&pic, x0 as i64 + ox, y0 as i64 + oy);
            for i in 0..4 {
                s[i] += p[i] * weight;
            }
        }
        if s[3] <= 0.0 {
            continue;
        }
        let under = dst.0;
        let ua = under[3] as f32 / 255.0 * (1.0 - s[3]);
        let a = s[3] + ua;
        let c = |i: usize| ((s[i] + under[i] as f32 * ua) / a).round().clamp(0.0, 255.0) as u8;
        *dst = Rgba([c(0), c(1), c(2), (a * 255.0).round() as u8]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_resize() {
        let l = Layer { w: 100, h: 100, x: 0.0, y: 0.0, scale: 1.0, angle: 0.0, keep_base: false, ..Default::default() };
        // Bottom-right pulled to twice the size: top-left (-5,-5) stays.
        let r = resize(l, (10.0, 10.0), 2, (15.0, 15.0), false);
        assert_eq!((r.scale, r.x, r.y), (2.0, 5.0, 5.0));
        let r = resize(l, (10.0, 10.0), 2, (10.0, 10.0), true);
        assert_eq!((r.scale, r.x, r.y), (2.0, 0.0, 0.0));
        // Dragging past the anchor must not flip or vanish.
        assert_eq!(resize(l, (10.0, 10.0), 2, (-50.0, -50.0), false).scale, 0.001);
    }

    #[test]
    fn crop_stretch_colour() {
        let mut src = RgbaImage::from_pixel(4, 4, Rgba([255, 0, 0, 255]));
        for x in 0..2 {
            for y in 0..4 {
                src.put_pixel(x, y, Rgba([0, 0, 255, 255]));
            }
        }
        // Left half cut away, the red rest doubled in width and turned green.
        let l = Layer { w: 8, h: 4, crop: [0.5, 0.0, 0.0, 0.0], stretch: 2.0, colour: [120.0, 1.0, 1.0], ..Default::default() };
        let out = render(&src, None, l, 1);
        assert_eq!(*out.get_pixel(3, 2), Rgba([0, 255, 0, 255]));
        assert_eq!((out.get_pixel(1, 2)[3], out.get_pixel(6, 2)[3]), (0, 0));
        assert_eq!(l.size_of((4, 4)), (4.0, 4.0));
        // Records written before these fields existed still load.
        let old: Layer = serde_json::from_str(r#"{"w":2,"h":3,"x":0,"y":0,"scale":1,"angle":0,"keep_base":false}"#).unwrap();
        assert_eq!((old.h, old.stretch, old.colour), (3, 1.0, PLAIN));
        assert!(serde_json::from_str::<Layer>(r#"{"blank":[]}"#).is_err());
    }

    #[test]
    fn resample_keeps_edges_clean() {
        // White next to fully transparent black: the edge must stay white, only fading.
        let img = RgbaImage::from_fn(8, 8, |x, _| if x < 4 { Rgba([255; 4]) } else { Rgba([0; 4]) });
        for (size, sharpen) in [(16, true), (4, false)] {
            let out = resample(&img, size, size, sharpen);
            assert_eq!(out.dimensions(), (size, size));
            assert!(out.pixels().all(|p| p[3] == 0 || p.0[..3].iter().all(|&c| c >= 254)));
        }
    }

    #[test]
    fn huge_enlargement_keeps_proportions() {
        // Left half red, right half blue, wide picture blown up far past the limit.
        let src = RgbaImage::from_fn(1000, 100, |x, _| if x < 500 { Rgba([255, 0, 0, 255]) } else { Rgba([0, 0, 255, 255]) });
        let l = Layer { w: 100, h: 100, x: -5000.0 + 100.0, scale: 10.0, ..Default::default() };
        // The picture spans 10000 x 1000 around x = -4900, so its right edge is at +100: all blue here.
        let out = render(&src, None, l, 2);
        assert_eq!(*out.get_pixel(100, 100), Rgba([0, 0, 255, 255]));
        let out = render(&src, None, Layer { x: 20.0, ..l }, 2);
        assert!(out.get_pixel(100, 100)[0] > 240 && out.get_pixel(180, 100)[2] > 240, "the middle seam stays at x = 20");
    }

    #[test]
    fn places_and_rotates() {
        let red = Rgba([255, 0, 0, 255]);
        let src = RgbaImage::from_pixel(4, 2, red);
        let mut l = Layer { w: 8, h: 8, x: 2.0, y: 0.0, scale: 1.0, angle: 0.0, keep_base: false, ..Default::default() };
        let out = render(&src, None, l, 1);
        assert_eq!(*out.get_pixel(5, 3), red);
        assert_eq!(out.get_pixel(1, 3)[3], 0);
        l.angle = 90.0;
        let out = render(&src, None, l, 2);
        assert_eq!(out.dimensions(), (16, 16));
        assert_eq!(*out.get_pixel(12, 5), red);
        assert_eq!(out.get_pixel(9, 8)[3], 0);
    }
}
