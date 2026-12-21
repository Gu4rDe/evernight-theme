//! Static frame and separately positioned, reusable Kitty image placements.
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{imageops, RgbaImage};
use ratatui::layout::Rect;
use std::io::{self, Write};

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Options {
    pub hd: bool,
    pub integer: bool,
    pub scale: u8,
    pub smooth: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Layout {
    pub screen: Rect,
    pub region: Rect,
    pub settings: bool,
    pub cell: (u32, u32),
    pub options: Options,
}

pub fn cell_size() -> Option<(u32, u32)> {
    let s = crossterm::terminal::window_size().ok()?;
    // The window can include spare pixels beyond the last complete cell.
    let w = s.width.checked_div(s.columns)?;
    let h = s.height.checked_div(s.rows)?;
    (w > 0 && h > 0).then_some((w.into(), h.into()))
}

impl Layout {
    fn dimensions(&self, src: &RgbaImage) -> (u32, u32) {
        let density = if self.options.hd && !self.settings {
            4
        } else {
            1
        };
        let (sw, sh) = (src.width() / density, src.height() / density);
        let (cw, ch) = self.cell;
        let fit = (self.region.width as f64 * cw as f64 / sw as f64)
            .min(self.region.height as f64 * ch as f64 / sh as f64);
        let mut factor = fit;
        if self.options.scale > 0 {
            factor = factor.min(f64::from(self.options.scale));
        }
        if self.options.integer && factor >= 1.0 {
            factor = factor.floor();
        }
        // Bound the decoded frame cache even in very large terminal windows.
        factor = factor.min(if self.settings { 2.0 } else { 6.0 });
        (
            (factor * sw as f64).round().max(1.) as u32,
            (factor * sh as f64).round().max(1.) as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layout() -> Layout {
        Layout {
            screen: Rect::new(0, 0, 88, 36),
            region: Rect::new(0, 3, 88, 21),
            cell: (10, 22),
            settings: false,
            options: Options {
                integer: true,
                ..Options::default()
            },
        }
    }
    #[test]
    fn fit_and_scale() {
        let art = RgbaImage::new(118, 108);
        let mut l = layout();
        assert_eq!(l.dimensions(&art), (472, 432));
        l.options.hd = true;
        assert_eq!(l.dimensions(&RgbaImage::new(472, 432)), (472, 432));
        l.options.hd = false;
        l.options.scale = 2;
        assert_eq!(l.dimensions(&art), (236, 216));
        l.region.height = 4;
        assert_eq!(l.dimensions(&art), (96, 88));
        l.settings = true;
        l.region = Rect::new(2, 2, 34, 17);
        assert_eq!(l.dimensions(&RgbaImage::new(309, 309)), (309, 309));
    }
    #[test]
    fn cached_cycle_and_resize() {
        let mut g = Graphics::default();
        let mut out = Vec::new();
        let mut l = layout();
        l.options.scale = 1;
        let frame = RgbaImage::new(8, 8);
        let background = || RgbaImage::new(2, 2);
        for n in 0..10 {
            g.render(&mut out, l, n, &frame, background).unwrap();
        }
        out.clear();
        for n in 0..10 {
            g.render(&mut out, l, n, &frame, || panic!("background re-upload"))
                .unwrap();
        }
        let cycle = String::from_utf8(out).unwrap();
        assert!(!cycle.contains("a=t,"));
        assert_eq!(cycle.matches("a=p,").count(), 10);
        let mut out = Vec::new();
        l.cell = (12, 24);
        g.render(&mut out, l, 0, &frame, background).unwrap();
        let resized = String::from_utf8(out).unwrap();
        assert_eq!(resized.matches("d=I,").count(), 11);
        assert_eq!(resized.matches("a=t,").count(), 2);
    }
}

#[derive(Default)]
pub struct Graphics {
    layout: Option<Layout>,
    uploaded: u32,
    visible: Option<usize>,
}

// One image for the frame, plus up to 16 for the animation.
fn id(slot: usize) -> u32 {
    std::process::id().wrapping_mul(32) + slot as u32 + 1
}

fn upload(out: &mut impl Write, slot: usize, img: &RgbaImage) -> io::Result<()> {
    let data = STANDARD.encode(img.as_raw());
    let mut chunks = data.as_bytes().chunks(4096).peekable();
    let mut first = true;
    while let Some(chunk) = chunks.next() {
        write!(out, "\x1b_G")?;
        if first {
            write!(
                out,
                "a=t,f=32,i={},s={},v={},",
                id(slot),
                img.width(),
                img.height()
            )?;
            first = false;
        }
        write!(out, "q=2,m={};", u8::from(chunks.peek().is_some()))?;
        out.write_all(chunk)?;
        write!(out, "\x1b\\")?;
    }
    Ok(())
}

impl Graphics {
    fn release(&mut self, out: &mut impl Write) -> io::Result<()> {
        for slot in 0..=16 {
            if self.uploaded & (1 << slot) != 0 {
                write!(out, "\x1b_Ga=d,d=I,i={},q=2\x1b\\", id(slot))?;
            }
        }
        *self = Self::default();
        Ok(())
    }
    pub fn clear(&mut self) -> io::Result<()> {
        if self.layout.is_none() {
            return Ok(());
        }
        let mut out = io::stdout().lock();
        self.release(&mut out)?;
        out.flush()
    }
    pub fn show(
        &mut self,
        layout: Layout,
        index: usize,
        frame: &RgbaImage,
        background: impl FnOnce() -> RgbaImage,
    ) -> io::Result<()> {
        let mut out = io::stdout().lock();
        self.render(&mut out, layout, index, frame, background)?;
        out.flush()
    }
    fn render(
        &mut self,
        out: &mut impl Write,
        layout: Layout,
        index: usize,
        frame: &RgbaImage,
        background: impl FnOnce() -> RgbaImage,
    ) -> io::Result<()> {
        let slot = index + 1;
        if self.layout != Some(layout) {
            self.release(out)?;
            upload(out, 0, &background())?;
            self.uploaded = 1;
            self.layout = Some(layout);
            let s = layout.screen;
            write!(
                out,
                "\x1b7\x1b[{};{}H\x1b_Ga=p,i={},p=1,c={},r={},C=1,z=-1073741827,q=2\x1b\\\x1b8",
                s.y + 1,
                s.x + 1,
                id(0),
                s.width,
                s.height
            )?;
        }
        if self.visible == Some(slot) || layout.region.height == 0 {
            return Ok(());
        }
        let (width, height) = layout.dimensions(frame);
        if self.uploaded & (1 << slot) == 0 {
            if frame.dimensions() == (width, height) {
                upload(out, slot, frame)?;
            } else {
                let filter = if layout.options.hd && !layout.settings && width < frame.width() {
                    imageops::FilterType::Lanczos3
                } else if layout.options.smooth {
                    imageops::FilterType::Triangle
                } else {
                    imageops::FilterType::Nearest
                };
                upload(out, slot, &imageops::resize(frame, width, height, filter))?;
            }
            self.uploaded |= 1 << slot;
        }
        let r = layout.region;
        let (cw, ch) = layout.cell;
        let x = (u32::from(r.width) * cw - width) / 2;
        let y = (u32::from(r.height) * ch - height) / 2;
        let col = u32::from(r.x) + x / cw + 1;
        let row = u32::from(r.y) + y / ch + 1;
        // Lowercase d=i removes the placement but retains the uploaded pixels.
        // Omitting c/r requests native pixel dimensions, without terminal scaling.
        if let Some(old) = self.visible {
            write!(out, "\x1b_Ga=d,d=i,i={},q=2\x1b\\", id(old))?;
        }
        write!(
            out,
            "\x1b7\x1b[{row};{col}H\x1b_Ga=p,i={},p=1,X={},Y={},C=1,z=-1073741826,q=2\x1b\\\x1b8",
            id(slot),
            x % cw,
            y % ch
        )?;
        self.visible = Some(slot);
        Ok(())
    }
}
