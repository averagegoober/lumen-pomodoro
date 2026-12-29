//! Lightweight presentation with a premultiplied BGRA DIB and a cached backdrop.
use egui::{
    Color32, ImageData, Pos2, TextureId, TexturesDelta,
    epaint::{ClippedPrimitive, Primitive, Vertex},
};
use std::{
    cell::Cell,
    collections::HashMap,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut [u8; 4],
    width: usize,
    height: usize,
}
impl Surface {
    fn new(width: usize, height: usize) -> Self {
        // A top-down DIB lets the software renderer write directly to the presentation buffer.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
            assert!(!bitmap.is_null() && !ptr.is_null());
            let old = SelectObject(dc, bitmap);
            Self {
                dc,
                bitmap,
                old,
                bits: ptr.cast(),
                width,
                height,
            }
        }
    }
    fn pixels(&mut self) -> &mut [[u8; 4]] {
        // The selected bitmap stays alive for the whole borrow. No other thread owns this DC.
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.width * self.height) }
    }
    fn show(&self, hwnd: HWND) {
        let size = SIZE {
            cx: self.width as i32,
            cy: self.height as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                null(),
                &size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                panic!(
                    "Layered presentation failed: {}",
                    std::io::Error::last_os_error()
                )
            }
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Texture {
    width: usize,
    pixels: Vec<Color32>,
}
#[derive(Clone, Copy, PartialEq, Default)]
struct Theme {
    rgb: [u8; 3],
    phase: u8,
}
pub struct Glass {
    hwnd: HWND,
    surface: Option<Surface>,
    textures: HashMap<TextureId, Texture>,
    theme: Cell<Theme>,
    cached: Option<(Theme, f32)>,
    backdrop: Vec<[u8; 4]>,
    field: Vec<[u8; 4]>,
}
impl Glass {
    pub fn new(w: &Window) -> Self {
        let RawWindowHandle::Win32(handle) = w.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        let hwnd = handle.hwnd.get() as HWND;
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED as isize);
        }
        Self {
            hwnd,
            surface: None,
            textures: HashMap::new(),
            theme: Cell::default(),
            cached: None,
            backdrop: Vec::new(),
            field: crate::lights::blurred(),
        }
    }
    pub fn draw(&self, _: &egui::Ui, phase: f32, rgb: [u8; 3]) {
        self.theme.set(Theme {
            rgb,
            phase: (phase * 8.).round() as u8,
        })
    }
    pub fn release_buffers(&mut self) {
        self.surface = None;
        self.backdrop = Vec::new();
        self.cached = None;
    }
    pub fn present(
        &mut self,
        w: &Window,
        scale: f32,
        shapes: &[ClippedPrimitive],
        delta: &TexturesDelta,
    ) {
        let size = w.inner_size();
        let (width, height) = (size.width as usize, size.height as usize);
        if width == 0 || height == 0 {
            return;
        }
        if self
            .surface
            .as_ref()
            .is_none_or(|s| s.width != width || s.height != height)
        {
            self.surface = Some(Surface::new(width, height));
            self.cached = None;
            self.backdrop = vec![[0; 4]; width * height];
        }
        for (id, change) in delta
            .set
            .iter()
            .flat_map(|(id, list)| list.iter().map(move |item| (id, item)))
        {
            let ImageData::Color(image) = &change.image;
            if let Some([x, y]) = change.pos {
                let dst = self.textures.get_mut(id).unwrap();
                for (dy, line) in image.pixels().chunks_exact(image.width()).enumerate() {
                    let start = (y + dy) * dst.width + x;
                    dst.pixels[start..start + line.len()].copy_from_slice(line);
                }
            } else {
                self.textures.insert(
                    *id,
                    Texture {
                        width: image.width(),
                        pixels: image.pixels().to_vec(),
                    },
                );
            }
        }
        let key = (self.theme.get(), scale);
        if self.cached != Some(key) {
            background(&mut self.backdrop, width, height, scale, key.0, &self.field);
            self.cached = Some(key)
        }
        let surface = self.surface.as_mut().unwrap();
        let pixels = surface.pixels();
        pixels.copy_from_slice(&self.backdrop);
        for cmd in shapes {
            let Primitive::Mesh(mesh) = &cmd.primitive else {
                continue;
            };
            let Some(tex) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let clip = cmd.clip_rect;
            let lo = (clip.min * scale).round().max(Pos2::ZERO);
            let hi = (clip.max * scale)
                .round()
                .min(egui::pos2(width as f32, height as f32));
            for tri in mesh.indices.chunks_exact(3) {
                let v = |i: u32| {
                    let mut v = mesh.vertices[i as usize];
                    v.pos *= scale;
                    v
                };
                triangle(
                    pixels,
                    width,
                    lo,
                    hi,
                    tex,
                    [v(tri[0]), v(tri[1]), v(tri[2])],
                );
            }
        }
        #[cfg(feature = "png")]
        if std::env::var_os("LUMEN_PREVIEW").is_some() {
            let mut enc = png::Encoder::new(
                std::fs::File::create("target/lite.png").unwrap(),
                width as u32,
                height as u32,
            );
            enc.set_color(png::ColorType::Rgba);
            enc.write_header()
                .unwrap()
                .write_image_data(
                    &pixels
                        .iter()
                        .flat_map(|&[b, g, r, a]| {
                            Color32::from_rgba_premultiplied(r, g, b, a).to_srgba_unmultiplied()
                        })
                        .collect::<Vec<_>>(),
                )
                .unwrap();
        }
        surface.show(self.hwnd);
        for id in &delta.free {
            self.textures.remove(id);
        }
    }
}

// Barycentric interpolation in screen coordinates. Shared edges belong to one triangle.
fn triangle(
    dst: &mut [[u8; 4]],
    stride: usize,
    lo: Pos2,
    hi: Pos2,
    tex: &Texture,
    [a, mut b, mut c]: [Vertex; 3],
) {
    let cross = |p: Pos2, q: Pos2, r: Pos2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let area = cross(a.pos, b.pos, c.pos);
    if area.abs() < 0.0001 {
        return;
    }
    if area < 0. {
        std::mem::swap(&mut b, &mut c)
    }
    let inv = area.abs().recip();
    let min = a.pos.min(b.pos).min(c.pos).max(lo);
    let max = a.pos.max(b.pos).max(c.pos).min(hi);
    let edge = |p: Pos2, q: Pos2| q.y < p.y || (q.y == p.y && q.x > p.x);
    let textured = a.uv != Pos2::ZERO || b.uv != Pos2::ZERO || c.uv != Pos2::ZERO;
    let height = tex.pixels.len() / tex.width;
    for y in min.y.floor() as usize..max.y.ceil() as usize {
        for x in min.x.floor() as usize..max.x.ceil() as usize {
            let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            let (u, v, w) = (
                cross(b.pos, c.pos, p),
                cross(c.pos, a.pos, p),
                cross(a.pos, b.pos, p),
            );
            if u < 0.
                || v < 0.
                || w < 0.
                || (u == 0. && !edge(b.pos, c.pos))
                || (v == 0. && !edge(c.pos, a.pos))
                || (w == 0. && !edge(a.pos, b.pos))
            {
                continue;
            }
            let mix = |a: f32, b: f32, c: f32| (a * u + b * v + c * w) * inv;
            let sample = if textured {
                let tx = (mix(a.uv.x, b.uv.x, c.uv.x) * tex.width as f32) as usize;
                let ty = (mix(a.uv.y, b.uv.y, c.uv.y) * height as f32) as usize;
                tex.pixels[ty.min(height - 1) * tex.width + tx.min(tex.width - 1)]
            } else {
                Color32::WHITE
            };
            let src = |i: usize| {
                mix(a.color[i] as f32, b.color[i] as f32, c.color[i] as f32) * sample[i] as f32
                    / 255.
            };
            let alpha = src(3);
            let d = &mut dst[y * stride + x];
            let remaining = 1. - alpha / 255.;
            for (channel, s) in d.iter_mut().zip([src(2), src(1), src(0), alpha]) {
                *channel = (s + *channel as f32 * remaining + 0.5) as u8;
            }
        }
    }
}

// Software equivalent of the WGSL backdrop, evaluated only on size or theme changes.
fn background(
    out: &mut [[u8; 4]],
    width: usize,
    height: usize,
    scale: f32,
    theme: Theme,
    field: &[[u8; 4]],
) {
    let rgb = theme.rgb.map(|x| x as f32 / 255.);
    let tint = std::array::from_fn::<_, 3, _>(|i| {
        let t = theme.phase as f32 * 0.09;
        rgb[i] * rgb[i] * [0.51, 0.45, 0.56][i] * (1. - t) + rgb[i] * 0.42 * t
    });
    let smooth = |v: f32| {
        let v = v.clamp(0., 1.);
        v * v * (3. - 2. * v)
    };
    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        let py = (v - 0.5) * height as f32 / scale;
        let qy = py.abs() - height as f32 * 0.5 / scale + 32.;
        let sheen = (1. - v).powi(5) * 0.058;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let px = (u - 0.5) * width as f32 / scale;
            let qx = px.abs() - width as f32 * 0.5 / scale + 32.;
            let d = (qx.max(0.).powi(2) + qy.max(0.).powi(2)).sqrt() + qx.max(qy).min(0.) - 24.;
            let (nx, ny) = (
                px.signum() * qx.max(0.) + px * 0.0001,
                py.signum() * qy.max(0.) + py * 0.0001,
            );
            let len = (nx * nx + ny * ny).sqrt().max(0.000001);
            let (nx, ny) = (nx / len, ny / len);
            let edge = (-d.abs() * 0.11).exp();
            let tx = ((u - nx * edge * 0.092) * 80. - 0.5).clamp(0., 78.999);
            let ty = ((v - ny * edge * 0.092) * 112. - 0.5).clamp(0., 110.999);
            let j = ty as usize * 80 + tx as usize;
            let (fx, fy) = (tx.fract(), ty.fract());
            let light = |i: usize| {
                let row = |j: usize| field[j][i] as f32 * (1. - fx) + field[j + 1][i] as f32 * fx;
                (row(j) * (1. - fy) + row(j + 80) * fy) / 255.
            };
            let (r, g, b) = (light(0), light(1), light(2));
            let glint = (nx * 0.548 + ny * 0.837).powi(6);
            let rim = 1. - smooth(((d + 0.65).abs() - 0.25) / 0.9);
            let specular = sheen + edge * (0.038 + 0.16 * glint) + rim * (0.18 + 0.52 * glint);
            let a = 1. - smooth((d + 0.55) / 1.1);
            let alpha = 0.87 * a + 0.34 * (-d.max(0.) * 0.42).exp() * (1. - a);
            let channel = |i: usize| {
                let c = [0.043, 0.065, 0.121][i]
                    + r * tint[i]
                    + g * (rgb[(i + 2) % 3] * 0.1316 + rgb[i] * rgb[i] * 0.36)
                    + b * rgb[i] * 0.36
                    + specular;
                (c.min(1.) * 0.87 * a * 255.) as u8
            };
            out[y * width + x] = [channel(2), channel(1), channel(0), (alpha * 255.) as u8];
        }
    }
}
