use crate::{
    graphics::{self, Graphics, Layout, Options},
    theme::Config,
};
use image::{codecs::gif::GifDecoder, imageops, AnimationDecoder, Rgba, RgbaImage};
use ratatui::{layout::Rect, style::Color, Frame};
use std::{env, io};

#[derive(Clone, Copy, PartialEq)]
enum Artwork {
    Dance(usize),
    Settings(usize),
}

pub struct Portrait {
    dance: Vec<RgbaImage>,
    dancers: Vec<RgbaImage>,
    hd_dancers: Vec<RgbaImage>,
    frames: Vec<RgbaImage>,
    corner: RgbaImage,
    background: Rgba<u8>,
    native: bool,
    pending: Option<(Rect, Rect, Artwork)>,
    graphics: Graphics,
    options: Options,
    cell: Option<(u32, u32)>,
    small: Option<(Rect, Rect, Artwork, RgbaImage)>,
}

impl Portrait {
    pub fn load() -> image::ImageResult<Self> {
        let dance: Vec<_> =
            GifDecoder::new(&include_bytes!("../assets/evernight_dance_128.gif")[..])?
                .into_frames()
                .collect_frames()?
                .into_iter()
                .map(image::Frame::into_buffer)
                .collect();
        let hd_dancers = GifDecoder::new(&include_bytes!("../assets/evernight_dance_512.gif")[..])?
            .into_frames()
            .map(|frame| {
                let frame = frame?.into_buffer();
                let mut art = imageops::crop_imm(&frame, 20, 44, 472, 432).to_image();
                for y in 424..432 {
                    for x in 0..28 {
                        for u in [x, 471 - x] {
                            art.put_pixel(u, y, *dance[0].get_pixel(16, 16));
                        }
                    }
                }
                Ok(art)
            })
            .collect::<image::ImageResult<Vec<_>>>()?;
        let dancers = dance
            .iter()
            .map(|frame| {
                let mut art = imageops::crop_imm(frame, 5, 11, 118, 108).to_image();
                for y in 106..108 {
                    for x in 0..7 {
                        for u in [x, 117 - x] {
                            art.put_pixel(u, y, *frame.get_pixel(16, 16));
                        }
                    }
                }
                art
            })
            .collect();
        let mut frames: Vec<_> = GifDecoder::new(&include_bytes!("../assets/settings.gif")[..])?
            .into_frames()
            .collect_frames()?
            .into_iter()
            .map(image::Frame::into_buffer)
            .collect();
        let background = *frames[0].get_pixel(0, 0);
        // Isolate the L-shaped ornament from the cards and hair in the GIF.
        let mut corner = RgbaImage::from_pixel(60, 72, background);
        for x in 0..60 {
            for y in 0..72 {
                if x < 10 || y < 10 || x + y < 44 {
                    corner.put_pixel(x, y, *frames[0].get_pixel(x, y));
                    for frame in &mut frames {
                        for u in [x, 308 - x] {
                            for v in [y, 308 - y] {
                                frame.put_pixel(u, v, background);
                            }
                        }
                    }
                }
            }
        }
        for frame in &mut frames {
            for i in 0..309 {
                for edge in [0, 1, 307, 308] {
                    frame.put_pixel(edge, i, background);
                    frame.put_pixel(i, edge, background);
                }
            }
        }
        let native = matches!(env::var("TERM_PROGRAM").as_deref(), Ok("ghostty" | "kitty"))
            && env::var_os("TMUX").is_none()
            && env::var_os("STY").is_none();
        Ok(Self {
            dance,
            dancers,
            hd_dancers,
            frames,
            corner,
            background,
            native,
            pending: None,
            graphics: Graphics::default(),
            options: Options::default(),
            cell: None,
            small: None,
        })
    }
    pub fn begin(&mut self, c: &Config) {
        self.pending = None;
        if self.options.hd != c.hd {
            self.small = None;
        }
        self.options = Options {
            hd: c.hd,
            integer: c.pixel_perfect,
            scale: c.scale,
            smooth: c.smoothing,
        };
        self.cell = if self.native {
            graphics::cell_size()
        } else {
            None
        };
    }
    pub fn clear(&mut self) -> io::Result<()> {
        self.graphics.clear()
    }
    fn dance_panel(&self, area: Rect, image: Rect, i: usize) -> RgbaImage {
        let frame = &self.dance[i];
        // Keep the dancer at source resolution. Stretch only the straight parts
        // of the frame, preserving the corners and centered diamond cluster.
        let scale = if image.height == 0 {
            6
        } else {
            126_u32.div_ceil(u32::from(image.height.max(7))).max(6)
        };
        let width = u32::from(area.width) * scale / 2;
        let height = u32::from(area.height) * scale;
        let mut canvas = RgbaImage::from_pixel(width, height, *frame.get_pixel(16, 16));
        for y in 0..height {
            let edge = y.min(height - 1 - y);
            for x in 0..width {
                if edge >= 11 && x >= 5 && x < width - 5 {
                    continue;
                }
                let sx = if x < 12 {
                    x
                } else if x >= width - 12 {
                    128 - (width - x)
                } else if x.abs_diff(width / 2) < 17 {
                    64 + x - width / 2
                } else {
                    20
                };
                let sy = if edge < 11 { edge } else { 16 };
                canvas.put_pixel(x, y, *frame.get_pixel(sx, sy));
            }
        }
        if image.height > 0 {
            let available = u32::from(image.height) * scale;
            let size = available.min(108).min((width - 12) * 108 / 118);
            let art = if self.options.hd {
                imageops::resize(
                    &self.hd_dancers[i],
                    size * 118 / 108,
                    size,
                    imageops::FilterType::Triangle,
                )
            } else if size == 108 {
                self.dancers[i].clone()
            } else {
                imageops::resize(
                    &self.dancers[i],
                    size * 118 / 108,
                    size,
                    imageops::FilterType::Nearest,
                )
            };
            imageops::replace(
                &mut canvas,
                &art,
                ((width - art.width()) / 2).into(),
                (u32::from(image.y - area.y) * scale + (available - size) / 2).into(),
            );
        }
        if self.native && scale <= 8 && width * height <= 100_000 {
            imageops::resize(
                &canvas,
                width * 2,
                height * 2,
                imageops::FilterType::Nearest,
            )
        } else {
            canvas
        }
    }
    fn panel(&self, area: Rect, image: Rect, artwork: Artwork) -> RgbaImage {
        let i = match artwork {
            Artwork::Dance(i) => return self.dance_panel(area, image, i),
            Artwork::Settings(i) => i,
        };
        let scale = if area.width > 150 || area.height > 60 {
            5
        } else {
            10
        };
        let width = u32::from(area.width) * scale;
        let height = u32::from(area.height) * scale * 2;
        let mut canvas = RgbaImage::from_pixel(width, height, self.background);
        if image.height > 0 {
            let size = u32::from(image.height) * scale * 2;
            let art = imageops::resize(&self.frames[i], size, size, imageops::FilterType::Triangle);
            imageops::replace(
                &mut canvas,
                &art,
                i64::from(image.x - area.x) * i64::from(scale),
                i64::from(image.y - area.y) * i64::from(scale) * 2,
            );
        }
        for (x, y, pixel) in self.corner.enumerate_pixels() {
            if pixel == &self.background || y >= height / 2 {
                continue;
            }
            for u in [x, width - 1 - x] {
                for v in [y, height - 1 - y] {
                    canvas.put_pixel(u, v, *pixel);
                }
            }
        }
        canvas
    }
    pub fn draw(&mut self, f: &mut Frame, area: Rect, image: Rect, tick: usize) {
        self.draw_art(f, area, image, Artwork::Settings(tick % self.frames.len()));
    }
    pub fn home(&mut self, f: &mut Frame, area: Rect, image: Rect, tick: usize) {
        self.draw_art(f, area, image, Artwork::Dance(tick % self.dance.len()));
    }
    fn draw_art(&mut self, f: &mut Frame, area: Rect, image: Rect, i: Artwork) {
        if self.cell.is_some() {
            self.pending = Some((area, image, i));
            return;
        }
        if !matches!(&self.small,Some((a,b,n,_)) if *a==area && *b==image && *n==i) {
            let scaled = imageops::resize(
                &self.panel(area, image, i),
                area.width.into(),
                u32::from(area.height) * 2,
                imageops::FilterType::Triangle,
            );
            self.small = Some((area, image, i, scaled));
        }
        let img = &self.small.as_ref().unwrap().3;
        for y in 0..area.height {
            for x in 0..area.width {
                let rgb = |line: u16| {
                    let [r, g, b, a] = img.get_pixel(x.into(), line.into()).0;
                    if a < 100 {
                        Color::Reset
                    } else {
                        Color::Rgb(r, g, b)
                    }
                };
                f.buffer_mut()[(area.x + x, area.y + y)]
                    .set_char('▀')
                    .set_fg(rgb(y * 2))
                    .set_bg(rgb(y * 2 + 1));
            }
        }
    }
    pub fn flush(&mut self) -> io::Result<()> {
        let (Some((screen, region, art)), Some(cell)) = (self.pending, self.cell) else {
            return self.graphics.clear();
        };
        let (index, frame, settings) = match art {
            Artwork::Dance(i) if self.options.hd => (i, &self.hd_dancers[i], false),
            Artwork::Dance(i) => (i, &self.dancers[i], false),
            Artwork::Settings(i) => (i, &self.frames[i], true),
        };
        let layout = Layout {
            screen,
            region,
            settings,
            cell,
            options: self.options,
        };
        let mut graphics = std::mem::take(&mut self.graphics);
        let result = graphics.show(layout, index, frame, || {
            self.panel(screen, Rect::default(), art)
        });
        self.graphics = graphics;
        result
    }
}

#[test]
fn embedded_loop() {
    let mut p = Portrait::load().unwrap();
    p.native = false;
    assert_eq!(p.dance.len(), 10);
    assert_eq!(p.hd_dancers.len(), p.dance.len());
    assert!(p.hd_dancers.iter().all(|f| f.dimensions() == (472, 432)));
    assert!(p.dance.iter().all(|f| f.dimensions() == (128, 128)));
    for rows in [0, 4, 10, 14, 22] {
        let panel = Rect::new(0, 1, 60, rows + 9);
        let image = Rect::new(0, 4, 60, rows);
        let frame = p.dance_panel(panel, image, 0);
        assert_eq!(
            frame.get_pixel(frame.width() / 2, 4),
            p.dance[0].get_pixel(64, 4)
        );
        assert_eq!(
            frame.get_pixel(4, frame.height() - 5),
            p.dance[0].get_pixel(4, 4)
        );
    }
    assert_eq!(p.frames.len(), 16);
    assert_eq!(p.frames[0].dimensions(), (309, 309));
    assert_ne!(p.frames[0], p.frames[1]);
}
