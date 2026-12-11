//! Material 3 Expressive shape catalog.
//!
//! Forma shapes are deterministic, normalized approximations of the Material 3
//! Expressive set rather than pixel-for-pixel copies of Google's artwork. Each
//! outline is centered on `(0, 0)`, fits the unit optical box (coordinates are
//! clamped to `[-0.55, 0.55]`), and is safe to sample at any resolution.
//!
//! Coordinates use the screen convention: `x` grows to the right and `y` grows
//! downward. Shapes with a natural orientation (arrows, hearts, droplets) point
//! toward the top of the screen, i.e. toward negative `y`.
//!
//! All shapes are solid (the center is inside), and their proportions are
//! deliberate: [`ShapeKind::Oval`] is wider than tall while
//! [`ShapeKind::Pill`] and [`ShapeKind::Slanted`] are taller than wide.

use libm::{cosf, fabsf, floorf, sinf, sqrtf};

/// Number of shapes in the catalog.
pub const SHAPE_COUNT: usize = 36;

/// Minimum number of outline points returned by [`ShapeKind::outline`].
pub const MIN_OUTLINE_SAMPLES: usize = 12;

/// Largest absolute coordinate written by [`ShapeKind::outline`].
const MAX_COORD: f32 = 0.55;
/// Resolution used internally by [`ShapeKind::contains`].
const CONTAINS_SAMPLES: usize = 96;
/// Capacity of the dense path buffer used before resampling.
const PATH_CAPACITY: usize = 512;
const TAU: f32 = core::f32::consts::TAU;
const PI: f32 = core::f32::consts::PI;

/// A point in normalized shape space (center is `0.0, 0.0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Named Material 3 Expressive shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Circle,
    Square,
    Slanted,
    Arch,
    Fan,
    Arrow,
    SemiCircle,
    Oval,
    Pill,
    Triangle,
    Diamond,
    ClamShell,
    Pentagon,
    Gem,
    Sunny,
    Cookie4Sided,
    Cookie6Sided,
    Cookie7Sided,
    Cookie9Sided,
    Cookie12Sided,
    Ghostish,
    Clover4Leaf,
    Clover8Leaf,
    Burst,
    SoftBurst,
    Boom,
    SoftBoom,
    Flower,
    Puffy,
    PuffyDiamond,
    PixelCircle,
    PixelTriangle,
    Bun,
    Heart,
    Spiral,
    Droplet,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; SHAPE_COUNT] = [
        ShapeKind::Circle,
        ShapeKind::Square,
        ShapeKind::Slanted,
        ShapeKind::Arch,
        ShapeKind::Fan,
        ShapeKind::Arrow,
        ShapeKind::SemiCircle,
        ShapeKind::Oval,
        ShapeKind::Pill,
        ShapeKind::Triangle,
        ShapeKind::Diamond,
        ShapeKind::ClamShell,
        ShapeKind::Pentagon,
        ShapeKind::Gem,
        ShapeKind::Sunny,
        ShapeKind::Cookie4Sided,
        ShapeKind::Cookie6Sided,
        ShapeKind::Cookie7Sided,
        ShapeKind::Cookie9Sided,
        ShapeKind::Cookie12Sided,
        ShapeKind::Ghostish,
        ShapeKind::Clover4Leaf,
        ShapeKind::Clover8Leaf,
        ShapeKind::Burst,
        ShapeKind::SoftBurst,
        ShapeKind::Boom,
        ShapeKind::SoftBoom,
        ShapeKind::Flower,
        ShapeKind::Puffy,
        ShapeKind::PuffyDiamond,
        ShapeKind::PixelCircle,
        ShapeKind::PixelTriangle,
        ShapeKind::Bun,
        ShapeKind::Heart,
        ShapeKind::Spiral,
        ShapeKind::Droplet,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            ShapeKind::Circle => "Circle",
            ShapeKind::Square => "Square",
            ShapeKind::Slanted => "Slanted",
            ShapeKind::Arch => "Arch",
            ShapeKind::Fan => "Fan",
            ShapeKind::Arrow => "Arrow",
            ShapeKind::SemiCircle => "Semi Circle",
            ShapeKind::Oval => "Oval",
            ShapeKind::Pill => "Pill",
            ShapeKind::Triangle => "Triangle",
            ShapeKind::Diamond => "Diamond",
            ShapeKind::ClamShell => "Clam Shell",
            ShapeKind::Pentagon => "Pentagon",
            ShapeKind::Gem => "Gem",
            ShapeKind::Sunny => "Sunny",
            ShapeKind::Cookie4Sided => "Cookie 4-sided",
            ShapeKind::Cookie6Sided => "Cookie 6-sided",
            ShapeKind::Cookie7Sided => "Cookie 7-sided",
            ShapeKind::Cookie9Sided => "Cookie 9-sided",
            ShapeKind::Cookie12Sided => "Cookie 12-sided",
            ShapeKind::Ghostish => "Ghostish",
            ShapeKind::Clover4Leaf => "Clover 4-leaf",
            ShapeKind::Clover8Leaf => "Clover 8-leaf",
            ShapeKind::Burst => "Burst",
            ShapeKind::SoftBurst => "Soft Burst",
            ShapeKind::Boom => "Boom",
            ShapeKind::SoftBoom => "Soft Boom",
            ShapeKind::Flower => "Flower",
            ShapeKind::Puffy => "Puffy",
            ShapeKind::PuffyDiamond => "Puffy Diamond",
            ShapeKind::PixelCircle => "Pixel Circle",
            ShapeKind::PixelTriangle => "Pixel Triangle",
            ShapeKind::Bun => "Bun",
            ShapeKind::Heart => "Heart",
            ShapeKind::Spiral => "Spiral",
            ShapeKind::Droplet => "Droplet",
        }
    }

    /// Writes a closed, normalized outline and returns the number of points.
    ///
    /// At most `out.len().min(max(samples, 12))` points are written. Sampling
    /// zero points therefore still produces a usable low-resolution outline,
    /// and an empty output buffer returns zero.
    pub fn outline(self, samples: usize, out: &mut [Point]) -> usize {
        if out.is_empty() {
            return 0;
        }
        let target = samples.max(MIN_OUTLINE_SAMPLES).min(out.len());

        let mut path = [Point::new(0.0, 0.0); PATH_CAPACITY];
        let path_len = {
            let mut builder = PathBuilder::new(&mut path);
            self.build(&mut builder);
            builder.len()
        };

        if path_len < 3 {
            // Defensive fallback; every catalog shape builds a real path.
            for (index, point) in out[..target].iter_mut().enumerate() {
                let angle = TAU * index as f32 / target as f32;
                *point = clamp_point(Point::new(0.5 * cosf(angle), 0.5 * sinf(angle)));
            }
            return target;
        }

        let count = resample_closed(&path[..path_len], &mut out[..target]);
        for point in &mut out[..count] {
            *point = clamp_point(*point);
        }
        count
    }

    /// Returns whether a normalized point is inside the shape.
    ///
    /// Uses a 96-point outline and ray casting. All catalog shapes are solid,
    /// so the center `(0, 0)` is inside every shape.
    pub fn contains(self, point: Point) -> bool {
        if !point.x.is_finite() || !point.y.is_finite() {
            return false;
        }
        let mut outline = [Point::new(0.0, 0.0); CONTAINS_SAMPLES];
        let count = self.outline(CONTAINS_SAMPLES, &mut outline);
        if count < 3 {
            return false;
        }

        let mut inside = false;
        let mut previous = count - 1;
        for current in 0..count {
            let a = outline[current];
            let b = outline[previous];
            if (a.y > point.y) != (b.y > point.y) {
                let crossing = (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x;
                if point.x < crossing {
                    inside = !inside;
                }
            }
            previous = current;
        }
        inside
    }

    fn build(self, builder: &mut PathBuilder<'_>) {
        match self {
            ShapeKind::Circle => append_ellipse(builder, 0.5, 0.5, 192),
            ShapeKind::Square => append_rounded_rect(builder, 0.5, 0.5, 0.16),
            ShapeKind::Slanted => {
                let vertices = [
                    Point::new(-0.28, -0.5),
                    Point::new(0.42, -0.5),
                    Point::new(0.28, 0.5),
                    Point::new(-0.42, 0.5),
                ];
                rounded_polygon(builder, &vertices, 0.06, 6);
            }
            ShapeKind::Arch => build_arch(builder),
            ShapeKind::Fan => build_fan(builder),
            ShapeKind::Arrow => {
                let vertices = [
                    Point::new(0.0, -0.5),
                    Point::new(0.42, -0.12),
                    Point::new(0.16, -0.12),
                    Point::new(0.16, 0.48),
                    Point::new(-0.16, 0.48),
                    Point::new(-0.16, -0.12),
                    Point::new(-0.42, -0.12),
                ];
                rounded_polygon(builder, &vertices, 0.03, 4);
            }
            ShapeKind::SemiCircle => {
                append_arc(
                    builder,
                    Point::new(0.0, 0.25),
                    Point::new(0.5, 0.5),
                    PI,
                    TAU,
                    128,
                );
            }
            ShapeKind::Oval => append_ellipse(builder, 0.5, 0.32, 192),
            ShapeKind::Pill => append_rounded_rect(builder, 0.28, 0.5, 0.28),
            ShapeKind::Triangle => {
                let mut vertices = [Point::new(0.0, 0.0); 3];
                let count = regular_polygon(3, 0.5, -PI * 0.5, &mut vertices);
                rounded_polygon(builder, &vertices[..count], 0.02, 3);
            }
            ShapeKind::Diamond => {
                let mut vertices = [Point::new(0.0, 0.0); 4];
                let count = regular_polygon(4, 0.5, 0.0, &mut vertices);
                rounded_polygon(builder, &vertices[..count], 0.01, 2);
            }
            ShapeKind::ClamShell => build_clam_shell(builder),
            ShapeKind::Pentagon => {
                let mut vertices = [Point::new(0.0, 0.0); 5];
                let count = regular_polygon(5, 0.5, -PI * 0.5, &mut vertices);
                rounded_polygon(builder, &vertices[..count], 0.02, 3);
            }
            ShapeKind::Gem => {
                let vertices = [
                    Point::new(-0.22, -0.44),
                    Point::new(0.22, -0.44),
                    Point::new(0.42, -0.2),
                    Point::new(0.3, 0.1),
                    Point::new(0.0, 0.5),
                    Point::new(-0.3, 0.1),
                    Point::new(-0.42, -0.2),
                ];
                rounded_polygon(builder, &vertices, 0.02, 3);
            }
            ShapeKind::Sunny => scalloped_polygon(builder, 10, 0.5, 0.34, -PI * 0.5, 0.035, 6),
            ShapeKind::Cookie4Sided => scalloped_polygon(builder, 4, 0.5, 0.4, PI * 0.25, 0.1, 8),
            ShapeKind::Cookie6Sided => scalloped_polygon(builder, 6, 0.5, 0.42, 0.0, 0.08, 8),
            ShapeKind::Cookie7Sided => scalloped_polygon(builder, 7, 0.5, 0.42, 0.0, 0.07, 8),
            ShapeKind::Cookie9Sided => scalloped_polygon(builder, 9, 0.5, 0.43, 0.0, 0.07, 8),
            ShapeKind::Cookie12Sided => scalloped_polygon(builder, 12, 0.5, 0.44, 0.0, 0.06, 8),
            ShapeKind::Ghostish => build_ghostish(builder),
            ShapeKind::Clover4Leaf => scalloped_polygon(builder, 4, 0.5, 0.24, 0.0, 0.12, 10),
            ShapeKind::Clover8Leaf => scalloped_polygon(builder, 8, 0.5, 0.32, 0.0, 0.09, 10),
            ShapeKind::Burst => scalloped_polygon(builder, 12, 0.5, 0.3, 0.0, 0.0, 1),
            ShapeKind::SoftBurst => scalloped_polygon(builder, 12, 0.5, 0.38, 0.0, 0.05, 8),
            ShapeKind::Boom => scalloped_polygon(builder, 7, 0.5, 0.36, PI / 7.0, 0.0, 1),
            ShapeKind::SoftBoom => scalloped_polygon(builder, 7, 0.5, 0.42, PI / 7.0, 0.06, 8),
            ShapeKind::Flower => scalloped_polygon(builder, 6, 0.5, 0.26, 0.0, 0.1, 10),
            ShapeKind::Puffy => scalloped_polygon(builder, 8, 0.5, 0.47, PI * 0.125, 0.12, 10),
            ShapeKind::PuffyDiamond => {
                let vertices = [
                    Point::new(0.0, -0.5),
                    Point::new(0.38, -0.14),
                    Point::new(0.5, 0.0),
                    Point::new(0.38, 0.14),
                    Point::new(0.0, 0.5),
                    Point::new(-0.38, 0.14),
                    Point::new(-0.5, 0.0),
                    Point::new(-0.38, -0.14),
                ];
                rounded_polygon(builder, &vertices, 0.1, 8);
            }
            ShapeKind::PixelCircle => build_pixel_circle(builder),
            ShapeKind::PixelTriangle => build_pixel_triangle(builder),
            ShapeKind::Bun => {
                let vertices = [
                    Point::new(-0.46, 0.4),
                    Point::new(0.46, 0.4),
                    Point::new(0.5, 0.2),
                    Point::new(0.4, -0.18),
                    Point::new(0.2, -0.4),
                    Point::new(0.0, -0.46),
                    Point::new(-0.2, -0.4),
                    Point::new(-0.4, -0.18),
                    Point::new(-0.5, 0.2),
                ];
                rounded_polygon(builder, &vertices, 0.09, 8);
            }
            ShapeKind::Heart => build_heart(builder),
            ShapeKind::Spiral => build_spiral(builder),
            ShapeKind::Droplet => build_droplet(builder),
        }
    }
}

// ---------------------------------------------------------------------------
// Path construction helpers
// ---------------------------------------------------------------------------

/// Returns `value` when finite, otherwise `fallback`.
fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// Constrains a point to the normalized catalog bounds and removes NaNs.
fn clamp_point(point: Point) -> Point {
    let x = finite_or(point.x, 0.0).clamp(-MAX_COORD, MAX_COORD);
    let y = finite_or(point.y, 0.0).clamp(-MAX_COORD, MAX_COORD);
    Point::new(x, y)
}

/// Creates a finite, clamped custom point.
fn custom_point(x: f32, y: f32) -> Point {
    clamp_point(Point::new(x, y))
}

fn distance(a: Point, b: Point) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    sqrtf(dx * dx + dy * dy)
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// Incrementally builds a dense path, dropping duplicate points.
struct PathBuilder<'a> {
    points: &'a mut [Point],
    len: usize,
}

impl<'a> PathBuilder<'a> {
    fn new(points: &'a mut [Point]) -> Self {
        Self { points, len: 0 }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn push(&mut self, x: f32, y: f32) {
        if self.len >= self.points.len() {
            return;
        }
        let point = custom_point(x, y);
        if self.len > 0 {
            let last = self.points[self.len - 1];
            if fabsf(point.x - last.x) + fabsf(point.y - last.y) < 1.0e-6 {
                return;
            }
        }
        self.points[self.len] = point;
        self.len += 1;
    }

    fn quadratic(&mut self, start: Point, control: Point, end: Point, steps: usize) {
        let steps = steps.max(1);
        for index in 1..=steps {
            let t = index as f32 / steps as f32;
            let one_minus = 1.0 - t;
            self.push(
                one_minus * one_minus * start.x + 2.0 * one_minus * t * control.x + t * t * end.x,
                one_minus * one_minus * start.y + 2.0 * one_minus * t * control.y + t * t * end.y,
            );
        }
    }

    fn cubic(
        &mut self,
        start: Point,
        control_a: Point,
        control_b: Point,
        end: Point,
        steps: usize,
    ) {
        let steps = steps.max(1);
        for index in 1..=steps {
            let t = index as f32 / steps as f32;
            let one_minus = 1.0 - t;
            let a = one_minus * one_minus * one_minus;
            let b = 3.0 * one_minus * one_minus * t;
            let c = 3.0 * one_minus * t * t;
            let d = t * t * t;
            self.push(
                a * start.x + b * control_a.x + c * control_b.x + d * end.x,
                a * start.y + b * control_a.y + c * control_b.y + d * end.y,
            );
        }
    }
}

/// Appends an elliptical arc, including both endpoints.
fn append_arc(
    builder: &mut PathBuilder<'_>,
    center: Point,
    radii: Point,
    start_angle: f32,
    end_angle: f32,
    steps: usize,
) {
    let steps = steps.clamp(1, 128);
    for index in 0..=steps {
        let t = index as f32 / steps as f32;
        let angle = start_angle + (end_angle - start_angle) * t;
        builder.push(
            center.x + radii.x * cosf(angle),
            center.y + radii.y * sinf(angle),
        );
    }
}

fn append_ellipse(builder: &mut PathBuilder<'_>, radius_x: f32, radius_y: f32, steps: usize) {
    append_arc(
        builder,
        Point::new(0.0, 0.0),
        Point::new(radius_x, radius_y),
        0.0,
        TAU,
        steps,
    );
}

fn append_rounded_rect(
    builder: &mut PathBuilder<'_>,
    half_width: f32,
    half_height: f32,
    radius: f32,
) {
    let max_radius = if half_width < half_height {
        half_width
    } else {
        half_height
    };
    let radius = if radius < 0.0 {
        0.0
    } else if radius > max_radius {
        max_radius
    } else {
        radius
    };
    let steps = 12;

    builder.push(-half_width + radius, -half_height);
    append_arc(
        builder,
        Point::new(half_width - radius, -half_height + radius),
        Point::new(radius, radius),
        -PI * 0.5,
        0.0,
        steps,
    );
    append_arc(
        builder,
        Point::new(half_width - radius, half_height - radius),
        Point::new(radius, radius),
        0.0,
        PI * 0.5,
        steps,
    );
    append_arc(
        builder,
        Point::new(-half_width + radius, half_height - radius),
        Point::new(radius, radius),
        PI * 0.5,
        PI,
        steps,
    );
    append_arc(
        builder,
        Point::new(-half_width + radius, -half_height + radius),
        Point::new(radius, radius),
        PI,
        PI * 1.5,
        steps,
    );
}

/// Fills `vertices` with a regular polygon and returns the vertex count.
fn regular_polygon(sides: usize, radius: f32, rotation: f32, vertices: &mut [Point]) -> usize {
    let count = sides.min(vertices.len());
    if count == 0 {
        return 0;
    }
    for (index, vertex) in vertices.iter_mut().take(count).enumerate() {
        let angle = rotation + TAU * index as f32 / count as f32;
        *vertex = custom_point(radius * cosf(angle), radius * sinf(angle));
    }
    count
}

/// Emits a polygon with optionally rounded corners.
fn rounded_polygon(
    builder: &mut PathBuilder<'_>,
    vertices: &[Point],
    radius: f32,
    corner_steps: usize,
) {
    let count = vertices.len();
    if count < 3 {
        for vertex in vertices {
            builder.push(vertex.x, vertex.y);
        }
        return;
    }
    for index in 0..count {
        let current = vertices[index];
        let previous = vertices[(index + count - 1) % count];
        let next = vertices[(index + 1) % count];
        let previous_distance = distance(current, previous);
        let next_distance = distance(current, next);
        if radius <= 0.0 || previous_distance < 1.0e-6 || next_distance < 1.0e-6 {
            builder.push(current.x, current.y);
            continue;
        }
        let corner = if radius < previous_distance * 0.45 {
            radius
        } else {
            previous_distance * 0.45
        };
        let corner = if corner < next_distance * 0.45 {
            corner
        } else {
            next_distance * 0.45
        };
        let start = Point::new(
            current.x + (previous.x - current.x) / previous_distance * corner,
            current.y + (previous.y - current.y) / previous_distance * corner,
        );
        let end = Point::new(
            current.x + (next.x - current.x) / next_distance * corner,
            current.y + (next.y - current.y) / next_distance * corner,
        );
        builder.push(start.x, start.y);
        builder.quadratic(start, current, end, corner_steps);
    }
}

/// Emits a star/cookie outline with alternating outer and inner radii.
fn scalloped_polygon(
    builder: &mut PathBuilder<'_>,
    sides: usize,
    outer_radius: f32,
    inner_radius: f32,
    rotation: f32,
    corner_radius: f32,
    corner_steps: usize,
) {
    let sides = sides.clamp(3, 16);
    let mut vertices = [Point::new(0.0, 0.0); 32];
    let count = sides * 2;
    for (index, vertex) in vertices.iter_mut().take(count).enumerate() {
        let angle = rotation + PI * index as f32 / sides as f32;
        let radius = if index % 2 == 0 {
            outer_radius
        } else {
            inner_radius
        };
        *vertex = custom_point(radius * cosf(angle), radius * sinf(angle));
    }
    rounded_polygon(builder, &vertices[..count], corner_radius, corner_steps);
}

// ---------------------------------------------------------------------------
// Custom outlines
// ---------------------------------------------------------------------------

fn build_arch(builder: &mut PathBuilder<'_>) {
    append_arc(
        builder,
        Point::new(0.0, -0.08),
        Point::new(0.4, 0.4),
        PI,
        TAU,
        64,
    );
    builder.push(0.4, 0.44);
    append_arc(
        builder,
        Point::new(0.35, 0.44),
        Point::new(0.05, 0.06),
        0.0,
        PI * 0.5,
        8,
    );
    builder.push(-0.35, 0.5);
    append_arc(
        builder,
        Point::new(-0.35, 0.44),
        Point::new(0.05, 0.06),
        PI * 0.5,
        PI,
        8,
    );
}

fn build_fan(builder: &mut PathBuilder<'_>) {
    let apex = Point::new(0.0, 0.5);
    let radius = 0.95;
    let half_angle = 0.55;
    let start = -PI * 0.5 - half_angle;
    let end = -PI * 0.5 + half_angle;
    append_arc(builder, apex, Point::new(radius, radius), start, end, 64);

    let right = Point::new(radius * cosf(end), apex.y + radius * sinf(end));
    let left = Point::new(radius * cosf(start), apex.y + radius * sinf(start));
    let right_near = lerp(apex, right, 0.06);
    let left_near = lerp(apex, left, 0.06);
    builder.push(right_near.x, right_near.y);
    builder.quadratic(right_near, apex, left_near, 8);
}

fn build_clam_shell(builder: &mut PathBuilder<'_>) {
    append_arc(
        builder,
        Point::new(0.0, -0.06),
        Point::new(0.5, 0.38),
        PI,
        TAU,
        96,
    );
    let steps = 96;
    for index in 1..steps {
        let u = index as f32 / steps as f32;
        let x = 0.5 - u;
        let wave = fabsf(sinf(3.0 * PI * u));
        builder.push(x, 0.02 + 0.42 * wave);
    }
}

fn build_ghostish(builder: &mut PathBuilder<'_>) {
    append_arc(
        builder,
        Point::new(0.0, -0.03),
        Point::new(0.5, 0.47),
        PI,
        TAU,
        96,
    );
    builder.push(0.5, 0.38);
    builder.push(0.34, 0.42);
    builder.push(0.17, 0.26);
    builder.push(0.0, 0.44);
    builder.push(-0.17, 0.26);
    builder.push(-0.34, 0.42);
    builder.push(-0.5, 0.38);
}

fn build_pixel_circle(builder: &mut PathBuilder<'_>) {
    const ROWS: usize = 12;
    const RADIUS: f32 = 6.0;
    let mut widths = [1usize; ROWS];
    for (row, width) in widths.iter_mut().enumerate() {
        let y = row as f32 - (ROWS as f32 - 1.0) * 0.5;
        let rounded = floorf(sqrtf(RADIUS * RADIUS - y * y) + 0.5);
        *width = rounded.clamp(1.0, RADIUS) as usize;
    }
    push_pixel_stack(builder, &widths, 1.0 / ROWS as f32);
}

fn build_pixel_triangle(builder: &mut PathBuilder<'_>) {
    const ROWS: usize = 10;
    let mut widths = [1usize; ROWS];
    for (row, width) in widths.iter_mut().enumerate() {
        *width = row + 1;
    }
    push_pixel_stack(builder, &widths, 1.0 / ROWS as f32);
}

fn push_pixel_stack(builder: &mut PathBuilder<'_>, widths: &[usize], cell: f32) {
    let rows = widths.len();
    if rows == 0 {
        return;
    }
    let top = -0.5;
    builder.push(widths[0] as f32 * cell, top);
    for row in 0..rows {
        let y = top + (row + 1) as f32 * cell;
        builder.push(widths[row] as f32 * cell, y);
        if row + 1 < rows && widths[row + 1] != widths[row] {
            builder.push(widths[row + 1] as f32 * cell, y);
        }
    }
    builder.push(-(widths[rows - 1] as f32) * cell, 0.5);
    for row in (0..rows).rev() {
        let y = top + row as f32 * cell;
        builder.push(-(widths[row] as f32) * cell, y);
        if row > 0 && widths[row - 1] != widths[row] {
            builder.push(-(widths[row - 1] as f32) * cell, y);
        }
    }
}

fn build_heart(builder: &mut PathBuilder<'_>) {
    let steps = 256;
    for index in 0..steps {
        let t = TAU * index as f32 / steps as f32;
        let s = sinf(t);
        let raw = 13.0 * cosf(t) - 5.0 * cosf(2.0 * t) - 2.0 * cosf(3.0 * t) - cosf(4.0 * t);
        builder.push(0.5 * s * s * s, -(raw + 2.4) * 0.0335);
    }
}

fn build_spiral(builder: &mut PathBuilder<'_>) {
    let steps = 256;
    for index in 0..steps {
        let t = index as f32 / steps as f32;
        let angle = t * TAU - PI * 0.5;
        let radius = 0.1 + 0.4 * t;
        builder.push(radius * cosf(angle), radius * sinf(angle));
    }
}

fn build_droplet(builder: &mut PathBuilder<'_>) {
    let tip = Point::new(0.0, -0.5);
    let bottom = Point::new(0.0, 0.5);
    builder.push(tip.x, tip.y);
    builder.cubic(
        tip,
        Point::new(0.06, -0.4),
        Point::new(0.75, 0.18),
        bottom,
        128,
    );
    builder.cubic(
        bottom,
        Point::new(-0.75, 0.18),
        Point::new(-0.06, -0.4),
        tip,
        128,
    );
}

// ---------------------------------------------------------------------------
// Resampling and geometry queries
// ---------------------------------------------------------------------------

/// Resamples a closed source path to `out.len()` evenly spaced points.
fn resample_closed(source: &[Point], out: &mut [Point]) -> usize {
    let target = out.len();
    if target == 0 {
        return 0;
    }
    let source_len = source.len();
    if source_len == 0 {
        for point in out.iter_mut() {
            *point = Point::new(0.0, 0.0);
        }
        return target;
    }
    if source_len < 2 {
        for point in out.iter_mut() {
            *point = source[0];
        }
        return target;
    }

    let mut total = 0.0;
    let mut segment = 0;
    let mut segment_start = 0.0;
    let mut segment_length = distance(source[0], source[1 % source_len]);
    for index in 0..source_len {
        total += distance(source[index], source[(index + 1) % source_len]);
    }
    if total <= 1.0e-6 {
        for point in out.iter_mut() {
            *point = source[0];
        }
        return target;
    }

    for (index, output) in out.iter_mut().enumerate() {
        let wanted = total * index as f32 / target as f32;
        let mut guard = 0;
        while segment_start + segment_length < wanted && guard <= source_len {
            segment_start += segment_length;
            segment = (segment + 1) % source_len;
            segment_length = distance(source[segment], source[(segment + 1) % source_len]);
            guard += 1;
        }
        let start = source[segment];
        let end = source[(segment + 1) % source_len];
        let t = if segment_length > 1.0e-9 {
            (wanted - segment_start) / segment_length
        } else {
            0.0
        };
        *output = lerp(start, end, t.clamp(0.0, 1.0));
    }
    target
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline_of(kind: ShapeKind, samples: usize) -> ([Point; 128], usize) {
        let mut points = [Point::new(0.0, 0.0); 128];
        let count = kind.outline(samples, &mut points);
        (points, count)
    }

    fn shoelace_area(points: &[Point]) -> f32 {
        let mut sum = 0.0;
        for index in 0..points.len() {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            sum += a.x * b.y - b.x * a.y;
        }
        fabsf(sum) * 0.5
    }

    fn nearest_distance(point: Point, points: &[Point]) -> f32 {
        let mut best = f32::MAX;
        for candidate in points {
            let distance = distance(point, *candidate);
            if distance < best {
                best = distance;
            }
        }
        best
    }

    fn assert_reflection_symmetry(kind: ShapeKind) {
        let (points, count) = outline_of(kind, 96);
        let points = &points[..count];
        for point in points {
            let mirrored_x = Point::new(-point.x, point.y);
            let mirrored_y = Point::new(point.x, -point.y);
            assert!(
                nearest_distance(mirrored_x, points) <= 0.05,
                "{} is not x-symmetric near {:?}",
                kind.name(),
                point
            );
            assert!(
                nearest_distance(mirrored_y, points) <= 0.05,
                "{} is not y-symmetric near {:?}",
                kind.name(),
                point
            );
        }
    }

    #[test]
    fn catalog_size_matches_and_names_are_unique() {
        assert_eq!(ShapeKind::ALL.len(), SHAPE_COUNT);
        assert_eq!(SHAPE_COUNT, 36);
        assert_eq!(ShapeKind::ALL.len(), 36);

        let mut names: [&str; SHAPE_COUNT] = [""; SHAPE_COUNT];
        for (index, kind) in ShapeKind::ALL.iter().enumerate() {
            let name = kind.name();
            assert!(!name.is_empty());
            assert!(!names.contains(&name), "duplicate shape name: {name}");
            names[index] = name;
        }
    }

    #[test]
    fn outlines_are_deterministic_finite_and_solid() {
        for kind in ShapeKind::ALL {
            let (first, first_count) = outline_of(kind, 96);
            let (second, second_count) = outline_of(kind, 96);
            assert_eq!(first_count, second_count);
            assert!(first_count >= MIN_OUTLINE_SAMPLES);
            assert_eq!(&first[..first_count], &second[..second_count]);

            for point in &first[..first_count] {
                assert!(point.x.is_finite(), "{} produced NaN", kind.name());
                assert!(point.y.is_finite(), "{} produced NaN", kind.name());
                assert!(fabsf(point.x) <= 0.6, "{} x out of bounds", kind.name());
                assert!(fabsf(point.y) <= 0.6, "{} y out of bounds", kind.name());
            }
            let area = shoelace_area(&first[..first_count]);
            assert!(area > 0.02, "{} has degenerate area {area}", kind.name());
            assert!(
                kind.contains(Point::new(0.0, 0.0)),
                "{} should contain its center",
                kind.name()
            );
        }
    }

    #[test]
    fn square_like_shapes_are_reflection_symmetric() {
        assert_reflection_symmetry(ShapeKind::Circle);
        assert_reflection_symmetry(ShapeKind::Square);
        assert_reflection_symmetry(ShapeKind::Diamond);
        assert_reflection_symmetry(ShapeKind::Oval);
    }

    #[test]
    fn oval_is_wider_than_tall_and_pill_is_taller_than_wide() {
        let (points, count) = outline_of(ShapeKind::Oval, 96);
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for point in &points[..count] {
            min_x = if point.x < min_x { point.x } else { min_x };
            max_x = if point.x > max_x { point.x } else { max_x };
            min_y = if point.y < min_y { point.y } else { min_y };
            max_y = if point.y > max_y { point.y } else { max_y };
        }
        assert!(max_x - min_x > max_y - min_y);

        let (points, count) = outline_of(ShapeKind::Pill, 96);
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for point in &points[..count] {
            min_x = if point.x < min_x { point.x } else { min_x };
            max_x = if point.x > max_x { point.x } else { max_x };
            min_y = if point.y < min_y { point.y } else { min_y };
            max_y = if point.y > max_y { point.y } else { max_y };
        }
        assert!(max_y - min_y > max_x - min_x);
    }

    #[test]
    fn tiny_and_empty_buffers_are_safe() {
        let mut small = [Point::new(0.0, 0.0); 5];
        let count = ShapeKind::Heart.outline(512, &mut small);
        assert_eq!(count, small.len());
        for point in small {
            assert!(point.x.is_finite() && point.y.is_finite());
        }

        let mut empty: [Point; 0] = [];
        assert_eq!(ShapeKind::Heart.outline(0, &mut empty), 0);

        let mut minimum = [Point::new(0.0, 0.0); 64];
        let count = ShapeKind::Spiral.outline(0, &mut minimum);
        assert_eq!(count, MIN_OUTLINE_SAMPLES);
    }
}
