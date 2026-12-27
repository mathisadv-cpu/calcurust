//! Dessin de l'interface par le processeur.
//!
//! OpenGL obligeait Windows à charger le pilote de la carte graphique, soit une centaine
//! de Mo pour quelques touches. Une image de la calculatrice se dessine ici en une
//! milliseconde, dans un simple tableau de pixels.

use egui::epaint::{ClippedPrimitive, Mesh, Primitive, Vertex};
use egui::{Color32, ImageData, TextureId, TexturesDelta};

#[derive(Default)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Pixels 0x00RRVVBB, ligne du haut en premier.
    pub pixels: Vec<u32>,
    atlas: Atlas,
}

/// Couverture (0 à 255) des caractères : la texture d'egui est toujours blanche.
#[derive(Default)]
struct Atlas {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

/// Zone de découpe en pixels : x0, y0, x1, y1 (bornes hautes exclues).
type Clip = [i32; 4];

fn mul(a: u32, b: u32) -> u32 {
    (a * b + 127) / 255
}

/// Pose une couleur à alpha prémultiplié sur un pixel.
fn blend(dst: &mut u32, [r, g, b, a]: [u32; 4]) {
    if a == 0 && r | g | b == 0 {
        return;
    }
    let keep = 255 - a;
    let d = *dst;
    let r = (r + mul(d >> 16 & 255, keep)).min(255);
    let g = (g + mul(d >> 8 & 255, keep)).min(255);
    let b = (b + mul(d & 255, keep)).min(255);
    *dst = r << 16 | g << 8 | b;
}

fn rgba(c: Color32) -> [u32; 4] {
    c.to_array().map(u32::from)
}

impl Atlas {
    fn sample(&self, u: f32, v: f32) -> f32 {
        let at = |x: i32, y: i32| {
            let x = x.clamp(0, self.width as i32 - 1) as usize;
            let y = y.clamp(0, self.height as i32 - 1) as usize;
            self.data[y * self.width + x] as f32
        };
        let (x, y) = (u * self.width as f32 - 0.5, v * self.height as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
        let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
        (top * (1.0 - fy) + bottom * fy) / 255.0
    }
}

impl Canvas {
    pub fn resize(&mut self, width: usize, height: usize) {
        if (width, height) != (self.width, self.height) {
            (self.width, self.height) = (width, height);
            // L'ancien tableau est libéré avant de réserver le nouveau.
            self.pixels = Vec::new();
            self.pixels = vec![0; width * height];
        }
    }

    pub fn update_textures(&mut self, delta: &TexturesDelta) {
        let Some(deltas) = delta.set.get(&TextureId::default()) else { return };
        for d in deltas {
            let ImageData::Color(image) = &d.image;
            let [w, h] = image.resolution();
            let coverage = image.pixels().iter().map(|p| p.a());
            if let Some([x, y]) = d.pos {
                let mut coverage = coverage;
                for row in y..y + h {
                    let start = row * self.atlas.width + x;
                    for (dst, src) in self.atlas.data[start..start + w].iter_mut().zip(&mut coverage) {
                        *dst = src;
                    }
                }
            } else {
                self.atlas = Atlas { width: w, height: h, data: coverage.collect() };
            }
        }
    }

    pub fn paint(&mut self, primitives: &[ClippedPrimitive], scale: f32) {
        for p in primitives {
            let Primitive::Mesh(mesh) = &p.primitive else { continue };
            let r = p.clip_rect;
            let clip = [
                ((r.min.x * scale).round() as i32).clamp(0, self.width as i32),
                ((r.min.y * scale).round() as i32).clamp(0, self.height as i32),
                ((r.max.x * scale).round() as i32).clamp(0, self.width as i32),
                ((r.max.y * scale).round() as i32).clamp(0, self.height as i32),
            ];
            if clip[0] < clip[2] && clip[1] < clip[3] {
                self.mesh(mesh, clip, scale);
            }
        }
    }

    fn mesh(&mut self, mesh: &Mesh, clip: Clip, scale: f32) {
        let vertex = |i: u32| {
            let mut v = mesh.vertices[i as usize];
            v.pos = (v.pos.to_vec2() * scale).to_pos2();
            v
        };
        let mut rest = &mesh.indices[..];
        while let [a, b, c, tail @ ..] = rest {
            rest = tail;
            let t = [vertex(*a), vertex(*b), vertex(*c)];
            // Un caractère : deux triangles formant un rectangle aligné sur les pixels.
            if let [d, e, f, after @ ..] = tail
                && [*d, *e] == [*c, *b]
                && t[0].uv != t[1].uv
                && self.glyph(t[0], t[1], t[2], vertex(*f), clip)
            {
                rest = after;
                continue;
            }
            self.triangle(t, clip);
        }
    }

    /// Copie un caractère pixel pour pixel ; `false` s'il faut passer par le cas général.
    fn glyph(&mut self, a: Vertex, b: Vertex, c: Vertex, d: Vertex, clip: Clip) -> bool {
        let same = |x: f32, y: f32| (x - y).abs() < 0.01;
        let (w, h) = (d.pos.x - a.pos.x, d.pos.y - a.pos.y);
        let (u, v) = (a.uv.x * self.atlas.width as f32, a.uv.y * self.atlas.height as f32);
        let (uw, vh) = (d.uv.x * self.atlas.width as f32 - u, d.uv.y * self.atlas.height as f32 - v);
        let aligned = same(a.pos.y, b.pos.y) && same(a.pos.x, c.pos.x) && same(b.pos.x, d.pos.x) && same(c.pos.y, d.pos.y);
        let whole = [a.pos.x, a.pos.y, u, v].iter().all(|&x| same(x, x.round()));
        let flat = a.color == b.color && a.color == c.color && a.color == d.color;
        if !(aligned && whole && flat && w > 0.0 && h > 0.0 && same(w, uw) && same(h, vh)) {
            return false;
        }
        let (x0, y0) = (a.pos.x.round() as i32, a.pos.y.round() as i32);
        let (u, v) = (u.round() as i32, v.round() as i32);
        let color = rgba(a.color);
        let (from, to) = (x0.max(clip[0]), (x0 + w.round() as i32).min(clip[2]));
        if from >= to {
            return true;
        }
        for y in y0.max(clip[1])..(y0 + h.round() as i32).min(clip[3]) {
            let src = (v + y - y0) as usize * self.atlas.width + (u + from - x0) as usize;
            let dst = y as usize * self.width;
            let line = &mut self.pixels[dst + from as usize..dst + to as usize];
            for (p, &cover) in line.iter_mut().zip(&self.atlas.data[src..]) {
                if cover != 0 {
                    blend(p, color.map(|c| mul(c, cover as u32)));
                }
            }
        }
        true
    }

    fn triangle(&mut self, mut t: [Vertex; 3], clip: Clip) {
        t.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
        let [a, b, c] = t;
        // Un pixel est dessiné si son centre est dans le triangle : deux triangles
        // voisins ne se recouvrent jamais et ne laissent pas de trou.
        let first = |v: f32| (v - 0.5).ceil() as i32;
        let (top, bottom) = (first(a.pos.y).max(clip[1]), first(c.pos.y).min(clip[3]));
        let edge = |p: Vertex, q: Vertex, y: f32| p.pos.x + (q.pos.x - p.pos.x) * ((y - p.pos.y) / (q.pos.y - p.pos.y));
        let area = (b.pos.x - a.pos.x) * (c.pos.y - a.pos.y) - (c.pos.x - a.pos.x) * (b.pos.y - a.pos.y);
        if area == 0.0 || !area.is_finite() {
            return;
        }
        let textured = a.uv != b.uv || a.uv != c.uv || a.uv != egui::epaint::WHITE_UV;
        let flat = a.color == b.color && a.color == c.color;

        // Variation d'une valeur le long de x et de y, à partir du sommet `a`.
        let slope = |va: f32, vb: f32, vc: f32| {
            let (db, dc) = (vb - va, vc - va);
            let dx = (db * (c.pos.y - a.pos.y) - dc * (b.pos.y - a.pos.y)) / area;
            let dy = (dc * (b.pos.x - a.pos.x) - db * (c.pos.x - a.pos.x)) / area;
            (va, dx, dy)
        };
        let [ca, cb, cc] = [a, b, c].map(|v| v.color.to_array().map(f32::from));
        let colors: [_; 4] = std::array::from_fn(|i| slope(ca[i], cb[i], cc[i]));
        let (u, v) = (slope(a.uv.x, b.uv.x, c.uv.x), slope(a.uv.y, b.uv.y, c.uv.y));

        for y in top..bottom {
            let cy = y as f32 + 0.5;
            let long = edge(a, c, cy);
            let short = if cy < b.pos.y { edge(a, b, cy) } else { edge(b, c, cy) };
            let from = first(long.min(short)).max(clip[0]);
            let to = first(long.max(short)).min(clip[2]);
            if from >= to {
                continue;
            }
            let start = y as usize * self.width;
            let line = &mut self.pixels[start + from as usize..start + to as usize];
            if flat && !textured {
                let color = rgba(a.color);
                if color[3] == 255 {
                    line.fill(color[0] << 16 | color[1] << 8 | color[2]);
                } else {
                    line.iter_mut().for_each(|p| blend(p, color));
                }
                continue;
            }
            let dy = cy - a.pos.y;
            for (p, x) in line.iter_mut().zip(from..) {
                let dx = x as f32 + 0.5 - a.pos.x;
                let at = |(base, sx, sy): (f32, f32, f32)| base + sx * dx + sy * dy;
                let cover = if textured { self.atlas.sample(at(u), at(v)) } else { 1.0 };
                blend(p, colors.map(|s| (at(s).clamp(0.0, 255.0) * cover + 0.5) as u32));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect, pos2};

    fn canvas() -> Canvas {
        let mut c = Canvas { atlas: Atlas { width: 4, height: 1, data: vec![255, 0, 128, 255] }, ..Default::default() };
        c.resize(10, 10);
        c
    }

    fn draw(c: &mut Canvas, mesh: Mesh) {
        let clip_rect = Rect::from_min_max(Pos2::ZERO, pos2(10.0, 10.0));
        c.paint(&[ClippedPrimitive { clip_rect, primitive: Primitive::Mesh(mesh) }], 1.0);
    }

    #[test]
    fn rectangle_covers_each_pixel_once() {
        let mut c = canvas();
        let mut m = Mesh::default();
        // Semi-transparent : un pixel dessiné deux fois serait plus clair.
        m.add_colored_rect(Rect::from_min_max(pos2(2.0, 3.0), pos2(7.0, 9.0)), Color32::from_white_alpha(100));
        draw(&mut c, m);
        for y in 0..10 {
            for x in 0..10 {
                let inside = (2..7).contains(&x) && (3..9).contains(&y);
                assert_eq!(c.pixels[y * 10 + x], if inside { 0x646464 } else { 0 }, "{x},{y}");
            }
        }
    }

    #[test]
    fn text_is_copied_and_clipped() {
        let mut c = canvas();
        let mut m = Mesh::default();
        let uv = Rect::from_min_max(pos2(0.25, 0.0), pos2(1.0, 1.0));
        m.add_rect_with_uv(Rect::from_min_max(pos2(8.0, 1.0), pos2(11.0, 2.0)), uv, Color32::from_rgb(255, 0, 0));
        draw(&mut c, m);
        assert_eq!(c.pixels[10..20], [0, 0, 0, 0, 0, 0, 0, 0, 0, 0x800000]);
        assert!(c.pixels[20..].iter().all(|&p| p == 0));
    }

    #[test]
    fn gradients_interpolate() {
        let mut c = canvas();
        let mut m = Mesh::default();
        m.colored_vertex(pos2(0.0, 0.0), Color32::BLACK);
        m.colored_vertex(pos2(10.0, 0.0), Color32::WHITE);
        m.colored_vertex(pos2(0.0, 10.0), Color32::BLACK);
        m.colored_vertex(pos2(10.0, 10.0), Color32::WHITE);
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        draw(&mut c, m);
        for x in 0..10 {
            let v = c.pixels[50 + x] & 255;
            assert!(v.abs_diff((x as u32 * 2 + 1) * 255 / 20) <= 1, "{x} {v}");
        }
    }
}
