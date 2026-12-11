//! Software XRGB8888 canvas for the Forma shell.
//!
//! The canvas writes through a pointer into the mapped DRM dumb buffer. All
//! drawing is clipped to the scanout and uses volatile writes because the GPU
//! may sample the buffer while the CPU renders.

use ochre_forma::font::{GLYPH_ADVANCE, GLYPH_HEIGHT, GLYPH_WIDTH, glyph, text_width};
use ochre_forma::shape::{Point, ShapeKind};

/// A rectangular area in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn right(self) -> u32 {
        self.x.saturating_add(self.width)
    }

    pub const fn bottom(self) -> u32 {
        self.y.saturating_add(self.height)
    }

    pub const fn center_x(self) -> u32 {
        self.x + self.width / 2
    }

    pub const fn center_y(self) -> u32 {
        self.y + self.height / 2
    }

    pub const fn inset(self, amount: u32) -> Self {
        Self {
            x: self.x.saturating_add(amount),
            y: self.y.saturating_add(amount),
            width: self.width.saturating_sub(amount * 2),
            height: self.height.saturating_sub(amount * 2),
        }
    }

    pub const fn contains(self, x: u32, y: u32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// Blends `source` over `destination` with 0..=255 coverage.
pub const fn blend(destination: u32, source: u32, alpha: u8) -> u32 {
    if alpha == 255 {
        return source & 0x00ff_ffff;
    }
    if alpha == 0 {
        return destination & 0x00ff_ffff;
    }
    let inverse = 255 - alpha as u32;
    let a = alpha as u32;
    let red = (((source >> 16) & 0xff) * a + ((destination >> 16) & 0xff) * inverse) / 255;
    let green = (((source >> 8) & 0xff) * a + ((destination >> 8) & 0xff) * inverse) / 255;
    let blue = ((source & 0xff) * a + (destination & 0xff) * inverse) / 255;
    (red << 16) | (green << 8) | blue
}

/// A software canvas over mapped scanout memory.
pub struct Canvas {
    buffer: *mut u8,
    pitch: usize,
    width: u32,
    height: u32,
}

impl Canvas {
    /// Creates a canvas over a mapped XRGB8888 framebuffer.
    ///
    /// # Safety
    ///
    /// `buffer` must point to at least `pitch * height` writable bytes that
    /// remain mapped and valid for the lifetime of the canvas.
    pub unsafe fn new(buffer: *mut u8, pitch: u32, width: u32, height: u32) -> Self {
        Self {
            buffer,
            pitch: pitch as usize,
            width,
            height,
        }
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    #[inline]
    fn write_pixel(&mut self, x: u32, y: u32, color: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        // SAFETY: new() guarantees pitch * height writable bytes; x and y are
        // bounded by the scanout width and height.
        unsafe {
            let address = self
                .buffer
                .add(y as usize * self.pitch + x as usize * 4)
                .cast::<u32>();
            core::ptr::write_volatile(address, color & 0x00ff_ffff);
        }
    }

    #[inline]
    fn read_pixel(&self, x: u32, y: u32) -> u32 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        // SAFETY: new() guarantees pitch * height readable bytes; x and y are
        // bounded by the scanout width and height.
        unsafe {
            let address = self
                .buffer
                .add(y as usize * self.pitch + x as usize * 4)
                .cast::<u32>();
            core::ptr::read_volatile(address) & 0x00ff_ffff
        }
    }

    pub fn fill_rect(&mut self, rect: Rect, color: u32) {
        let right = rect.right().min(self.width);
        let bottom = rect.bottom().min(self.height);
        let left = rect.x.min(self.width);
        let top = rect.y.min(self.height);
        if left >= right || top >= bottom {
            return;
        }
        let mut y = top;
        while y < bottom {
            let mut x = left;
            while x < right {
                self.write_pixel(x, y, color);
                x += 1;
            }
            y += 1;
        }
    }

    pub fn blend_rect(&mut self, rect: Rect, color: u32, alpha: u8) {
        let right = rect.right().min(self.width);
        let bottom = rect.bottom().min(self.height);
        let left = rect.x.min(self.width);
        let top = rect.y.min(self.height);
        let mut y = top;
        while y < bottom {
            let mut x = left;
            while x < right {
                let destination = self.read_pixel(x, y);
                self.write_pixel(x, y, blend(destination, color, alpha));
                x += 1;
            }
            y += 1;
        }
    }

    /// Fills a vertical gradient between two colors.
    pub fn fill_vertical_gradient(&mut self, top_color: u32, bottom_color: u32) {
        let mut y = 0;
        while y < self.height {
            let amount = if self.height <= 1 {
                0
            } else {
                ((y as u64 * 255) / (self.height - 1) as u64) as u8
            };
            self.fill_rect(
                Rect::new(0, y, self.width, 1),
                blend(top_color, bottom_color, amount),
            );
            y += 1;
        }
    }

    /// Fills a rounded rectangle using horizontal spans.
    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: u32, color: u32) {
        self.rounded_rect_spans(rect, radius, alpha::OPAQUE, color);
    }

    pub fn blend_rounded_rect(&mut self, rect: Rect, radius: u32, color: u32, alpha: u8) {
        self.rounded_rect_spans(rect, radius, alpha, color);
    }

    fn rounded_rect_spans(&mut self, rect: Rect, radius: u32, alpha: u8, color: u32) {
        let right = rect.right().min(self.width);
        let bottom = rect.bottom().min(self.height);
        let left = rect.x.min(self.width);
        let top = rect.y.min(self.height);
        if left >= right || top >= bottom {
            return;
        }
        let radius = radius.min(rect.width / 2).min(rect.height / 2);
        let mut y = top;
        while y < bottom {
            let inset = if radius == 0 {
                0
            } else if y < top + radius {
                corner_inset(radius, top + radius - 1 - y)
            } else if y >= bottom.saturating_sub(radius) {
                corner_inset(radius, y - (bottom - radius))
            } else {
                0
            };
            let row_left = left.saturating_add(inset);
            let row_right = right.saturating_sub(inset);
            let mut x = row_left;
            while x < row_right {
                if alpha == alpha::OPAQUE {
                    self.write_pixel(x, y, color);
                } else {
                    let destination = self.read_pixel(x, y);
                    self.write_pixel(x, y, blend(destination, color, alpha));
                }
                x += 1;
            }
            y += 1;
        }
    }

    /// Fills a circle.
    pub fn fill_circle(&mut self, center_x: u32, center_y: u32, radius: u32, color: u32) {
        self.circle_spans(center_x, center_y, radius, alpha::OPAQUE, color);
    }

    fn circle_spans(&mut self, center_x: u32, center_y: u32, radius: u32, alpha: u8, color: u32) {
        if radius == 0 {
            return;
        }
        let top = center_y.saturating_sub(radius);
        let bottom = center_y.saturating_add(radius).min(self.height - 1);
        let mut y = top;
        while y <= bottom {
            let dy = y as i64 - center_y as i64;
            let square = (radius as i64) * (radius as i64) - dy * dy;
            if square >= 0 {
                let half = integer_sqrt(square as u64) as u32;
                let left = center_x.saturating_sub(half);
                let right = center_x.saturating_add(half).min(self.width - 1);
                let mut x = left;
                while x <= right {
                    if alpha == alpha::OPAQUE {
                        self.write_pixel(x, y, color);
                    } else {
                        let destination = self.read_pixel(x, y);
                        self.write_pixel(x, y, blend(destination, color, alpha));
                    }
                    x += 1;
                }
            }
            y += 1;
        }
    }

    /// Fills a circular ring of the given thickness.
    pub fn stroke_circle(
        &mut self,
        center_x: u32,
        center_y: u32,
        radius: u32,
        thickness: u32,
        color: u32,
    ) {
        let outer = radius;
        let inner = radius.saturating_sub(thickness);
        let top = center_y.saturating_sub(outer);
        let bottom = center_y.saturating_add(outer).min(self.height - 1);
        let mut y = top;
        while y <= bottom {
            let dy = y as i64 - center_y as i64;
            let outer_square = (outer as i64) * (outer as i64) - dy * dy;
            if outer_square >= 0 {
                let outer_half = integer_sqrt(outer_square as u64) as u32;
                let left = center_x.saturating_sub(outer_half);
                let right = center_x.saturating_add(outer_half).min(self.width - 1);
                let mut x = left;
                while x <= right {
                    let dx = x as i64 - center_x as i64;
                    let inside_inner = dx * dx + dy * dy <= (inner as i64) * (inner as i64);
                    if !inside_inner {
                        self.write_pixel(x, y, color);
                    }
                    x += 1;
                }
            }
            y += 1;
        }
    }

    /// Draws a line with a square brush.
    pub fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thickness: u32, color: u32) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let step_x = if x0 < x1 { 1 } else { -1 };
        let step_y = if y0 < y1 { 1 } else { -1 };
        let mut error = dx + dy;
        let (mut x, mut y) = (x0, y0);
        loop {
            if thickness <= 1 {
                if x >= 0 && y >= 0 {
                    self.write_pixel(x as u32, y as u32, color);
                }
            } else {
                let half = (thickness / 2) as i32;
                let mut offset_y = -half;
                while offset_y <= half {
                    let mut offset_x = -half;
                    while offset_x <= half {
                        let px = x + offset_x;
                        let py = y + offset_y;
                        if px >= 0 && py >= 0 {
                            self.write_pixel(px as u32, py as u32, color);
                        }
                        offset_x += 1;
                    }
                    offset_y += 1;
                }
            }
            if x == x1 && y == y1 {
                break;
            }
            let doubled = error * 2;
            if doubled >= dy {
                error += dy;
                x += step_x;
            }
            if doubled <= dx {
                error += dx;
                y += step_y;
            }
        }
    }

    /// Draws a filled polygon from normalized(-like) points in screen space.
    pub fn fill_polygon(&mut self, points: &[Point], color: u32) {
        if points.len() < 3 {
            return;
        }
        let mut top = f32::MAX;
        let mut bottom = f32::MIN;
        let mut index = 0;
        while index < points.len() {
            top = top.min(points[index].y);
            bottom = bottom.max(points[index].y);
            index += 1;
        }
        let top = (libm::floorf(top) as i64).max(0) as u32;
        let bottom = (libm::ceilf(bottom) as i64).max(0) as u32;
        let bottom = bottom.min(self.height - 1);
        let mut y = top;
        while y <= bottom {
            let scan_y = y as f32 + 0.5;
            let mut intersections = [0_f32; 96];
            let mut count = 0;
            let mut edge = 0;
            while edge < points.len() && count < intersections.len() {
                let a = points[edge];
                let b = points[(edge + 1) % points.len()];
                if (a.y <= scan_y && b.y > scan_y) || (b.y <= scan_y && a.y > scan_y) {
                    let amount = (scan_y - a.y) / (b.y - a.y);
                    intersections[count] = a.x + amount * (b.x - a.x);
                    count += 1;
                }
                edge += 1;
            }
            // Insertion sort; the intersection list is small.
            let mut i = 1;
            while i < count {
                let value = intersections[i];
                let mut j = i;
                while j > 0 && intersections[j - 1] > value {
                    intersections[j] = intersections[j - 1];
                    j -= 1;
                }
                intersections[j] = value;
                i += 1;
            }
            let mut pair = 0;
            while pair + 1 < count {
                let left = intersections[pair].max(0.0) as u32;
                let right = intersections[pair + 1].min(self.width as f32) as u32;
                let mut x = left;
                while x < right {
                    self.write_pixel(x, y, color);
                    x += 1;
                }
                pair += 2;
            }
            y += 1;
        }
    }

    /// Draws a named Forma shape centered at `(center_x, center_y)`.
    pub fn fill_shape(
        &mut self,
        shape: ShapeKind,
        center_x: u32,
        center_y: u32,
        size: u32,
        color: u32,
    ) {
        let mut outline = [Point::default(); 96];
        let count = shape.outline(64, &mut outline);
        if count < 3 {
            return;
        }
        let mut screen = [Point::default(); 96];
        let mut index = 0;
        while index < count {
            screen[index] = Point::new(
                center_x as f32 + outline[index].x * size as f32,
                center_y as f32 + outline[index].y * size as f32,
            );
            index += 1;
        }
        self.fill_polygon(&screen[..count], color);
    }

    /// Draws text with the built-in 5x7 Forma glyphs.
    pub fn draw_text(&mut self, x: u32, y: u32, scale: u32, text: &str, color: u32) {
        if scale == 0 {
            return;
        }
        let mut cursor = x;
        for character in text.chars() {
            if let Some(bitmap) = glyph(character) {
                self.draw_glyph(cursor, y, scale, bitmap, color);
            }
            cursor = cursor.saturating_add((GLYPH_ADVANCE) * scale);
            if cursor >= self.width {
                break;
            }
        }
    }

    /// Draws text clipped to `max_width`; glyphs that would cross the limit
    /// are dropped instead of overlapping neighboring surfaces.
    pub fn draw_text_clipped(
        &mut self,
        x: u32,
        y: u32,
        scale: u32,
        text: &str,
        color: u32,
        max_width: u32,
    ) {
        if scale == 0 {
            return;
        }
        let limit = x.saturating_add(max_width);
        let advance = GLYPH_ADVANCE * scale;
        let mut cursor = x;
        for character in text.chars() {
            if cursor.saturating_add(advance) > limit {
                break;
            }
            if let Some(bitmap) = glyph(character) {
                self.draw_glyph(cursor, y, scale, bitmap, color);
            }
            cursor = cursor.saturating_add(advance);
        }
    }

    pub fn draw_text_centered(
        &mut self,
        center_x: u32,
        y: u32,
        scale: u32,
        text: &str,
        color: u32,
    ) {
        let width = text_width(text, scale);
        self.draw_text(center_x.saturating_sub(width / 2), y, scale, text, color);
    }

    pub fn draw_text_right(&mut self, right_x: u32, y: u32, scale: u32, text: &str, color: u32) {
        let width = text_width(text, scale);
        self.draw_text(right_x.saturating_sub(width), y, scale, text, color);
    }

    fn draw_glyph(&mut self, x: u32, y: u32, scale: u32, glyph: &[u8; 7], color: u32) {
        let mut row = 0;
        while row < GLYPH_HEIGHT {
            let bits = glyph[row as usize];
            let mut column = 0;
            while column < GLYPH_WIDTH {
                if bits & (1 << (GLYPH_WIDTH - 1 - column)) != 0 {
                    self.fill_rect(
                        Rect::new(x + column * scale, y + row * scale, scale, scale),
                        color,
                    );
                }
                column += 1;
            }
            row += 1;
        }
    }
}

mod alpha {
    pub const OPAQUE: u8 = 255;
}

fn corner_inset(radius: u32, distance: u32) -> u32 {
    if distance >= radius {
        return 0;
    }
    let r = radius as i64;
    let d = distance as i64;
    radius - integer_sqrt((r * r - d * d) as u64) as u32
}

fn integer_sqrt(value: u64) -> u64 {
    if value == 0 {
        return 0;
    }
    let mut result = value;
    let mut candidate = result.div_ceil(2);
    while candidate < result {
        result = candidate;
        candidate = (result + value / result) / 2;
    }
    result
}
