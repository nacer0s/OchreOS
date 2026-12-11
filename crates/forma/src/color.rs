//! HCT color space: CAM16 hue/chroma plus CIE L* tone.
//!
//! The conversions mirror Google's `material-color-utilities`. sRGB channels
//! are linearized, converted to D65 XYZ (Y on a 0..100 scale), and measured with
//! CAM16 under sRGB-like viewing conditions: D65 white point, a 200 lux
//! adapting field, L* 50 background, average surround, and no illuminant
//! discounting. Tone is L* derived from XYZ Y, which links tone differences to
//! WCAG contrast.
//!
//! Converting HCT back to sRGB follows the `HctSolver` strategy: first try the
//! exact CAM16 inverse (Newton iteration on J to hit the target Y); if that
//! color leaves the sRGB cube, intersect the constant-tone, constant-hue
//! surface with the cube and keep the maximum in-gamut chroma. Hue and tone are
//! preserved while chroma is reduced as little as possible.
//!
//! All transcendental math is routed through `libm` so this module works in
//! `no_std` builds. Invalid inputs are sanitized; no function panics.

use core::f32::consts::PI;
use libm::{atan2f, cbrtf, ceilf, cosf, expf, fabsf, floorf, powf, sinf, sqrtf};

/// A color in HCT space. Tone is CIE L* (0..100).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hct {
    pub hue: f32,
    pub chroma: f32,
    pub tone: f32,
}

impl Hct {
    /// Measures an opaque ARGB color in HCT space.
    ///
    /// Hue and chroma come from CAM16; tone is L* computed from XYZ Y. Alpha is
    /// ignored.
    pub fn from_argb(argb: u32) -> Self {
        let linear = linear_from_argb(argb);
        let (hue, chroma) = cam16_hue_chroma(linear);
        let tone = lstar_from_y(linear_luminance(linear));
        Self {
            hue: normalize_hue(hue),
            chroma: if chroma.is_finite() {
                chroma.max(0.0)
            } else {
                0.0
            },
            tone: sanitize_tone(tone),
        }
    }

    /// Converts an HCT color to opaque ARGB, gamut-mapping chroma as needed.
    pub fn to_argb(self) -> u32 {
        argb_from_hct(self.hue, self.chroma, self.tone)
    }

    /// Creates an HCT color and re-measures it after gamut mapping.
    pub fn from_hct(hue: f32, chroma: f32, tone: f32) -> Self {
        Self::from_argb(argb_from_hct(hue, chroma, tone))
    }
}

/// Converts HCT coordinates to opaque ARGB.
///
/// Hue is wrapped into `[0, 360)`, chroma is clamped to a finite non-negative
/// value, and tone is clamped to `0..=100`. Out-of-gamut chroma is reduced at
/// constant hue and tone.
pub fn argb_from_hct(hue: f32, chroma: f32, tone: f32) -> u32 {
    solve_to_int(
        normalize_hue(hue),
        sanitize_chroma(chroma),
        sanitize_tone(tone),
    )
}

/// Returns the CIE L* tone of an opaque ARGB color.
pub fn lstar_from_argb(argb: u32) -> f32 {
    lstar_from_y(linear_luminance(linear_from_argb(argb)))
}

/// Returns WCAG relative luminance for an opaque ARGB color.
pub fn relative_luminance(argb: u32) -> f32 {
    (linear_luminance(linear_from_argb(argb)) / 100.0).clamp(0.0, 1.0)
}

/// Returns the WCAG contrast ratio between two opaque ARGB colors.
pub fn contrast_ratio(a: u32, b: u32) -> f32 {
    let (lighter, darker) = {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        if la >= lb { (la, lb) } else { (lb, la) }
    };
    (lighter + 0.05) / (darker + 0.05)
}

// ---------------------------------------------------------------------------
// sRGB, linear RGB, and XYZ
// ---------------------------------------------------------------------------

/// sRGB (D65) matrix taking linear RGB on a 0..100 scale to XYZ on a 0..100
/// scale. These are the coefficients used by material-color-utilities.
const SRGB_TO_XYZ: [[f32; 3]; 3] = [
    [0.41233895, 0.35762064, 0.18051042],
    [0.2126, 0.7152, 0.0722],
    [0.01932141, 0.11916382, 0.9503448],
];

/// White point D65, scaled so Y = 100.
const WHITE_POINT: [f32; 3] = [95.047, 100.0, 108.883];

/// Converts one 8-bit sRGB channel to linear RGB on a 0..100 scale.
fn linearized(component: u8) -> f32 {
    let normalized = component as f32 / 255.0;
    if normalized <= 0.040_449_936 {
        normalized / 12.92 * 100.0
    } else {
        powf((normalized + 0.055) / 1.055, 2.4) * 100.0
    }
}

/// Converts linear RGB on a 0..100 scale to one 8-bit sRGB channel.
fn delinearized(component: f32) -> u8 {
    if !component.is_finite() {
        return 0;
    }
    let normalized = component.clamp(0.0, 100.0) / 100.0;
    let value = if normalized <= 0.003_130_8 {
        normalized * 12.92
    } else {
        1.055 * powf(normalized, 1.0 / 2.4) - 0.055
    };
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Decodes ARGB to linear RGB on a 0..100 scale. Alpha is ignored.
fn linear_from_argb(argb: u32) -> [f32; 3] {
    [
        linearized((argb >> 16) as u8),
        linearized((argb >> 8) as u8),
        linearized(argb as u8),
    ]
}

/// Encodes linear RGB on a 0..100 scale as opaque ARGB.
fn argb_from_linear(linear: [f32; 3]) -> u32 {
    let r = delinearized(linear[0]) as u32;
    let g = delinearized(linear[1]) as u32;
    let b = delinearized(linear[2]) as u32;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// Multiplies a column vector by a 3x3 matrix.
fn matmul3(vector: [f32; 3], matrix: [[f32; 3]; 3]) -> [f32; 3] {
    [
        vector[0] * matrix[0][0] + vector[1] * matrix[0][1] + vector[2] * matrix[0][2],
        vector[0] * matrix[1][0] + vector[1] * matrix[1][1] + vector[2] * matrix[1][2],
        vector[0] * matrix[2][0] + vector[1] * matrix[2][1] + vector[2] * matrix[2][2],
    ]
}

/// Converts linear RGB on a 0..100 scale to D65 XYZ on a 0..100 scale.
fn xyz_from_linear(linear: [f32; 3]) -> [f32; 3] {
    matmul3(linear, SRGB_TO_XYZ)
}

/// Luminance (XYZ Y) of a linear RGB color.
fn linear_luminance(linear: [f32; 3]) -> f32 {
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

// ---------------------------------------------------------------------------
// L* and viewing conditions
// ---------------------------------------------------------------------------

const LAB_E: f32 = 216.0 / 24_389.0;
const LAB_KAPPA: f32 = 24_389.0 / 27.0;

fn lab_f(t: f32) -> f32 {
    if t > LAB_E {
        cbrtf(t)
    } else {
        (LAB_KAPPA * t + 16.0) / 116.0
    }
}

/// Converts XYZ Y (0..100) to CIE L* (0..100).
fn lstar_from_y(y: f32) -> f32 {
    if y <= 0.0 {
        0.0
    } else if y >= 100.0 {
        100.0
    } else {
        116.0 * lab_f(y / 100.0) - 16.0
    }
}

/// Converts CIE L* (0..100) to XYZ Y (0..100).
fn y_from_lstar(lstar: f32) -> f32 {
    let lstar = sanitize_tone(lstar);
    if lstar > 8.0 {
        100.0 * powf((lstar + 16.0) / 116.0, 3.0)
    } else {
        lstar / LAB_KAPPA * 100.0
    }
}

/// CAM16 intermediate values that depend only on the viewing conditions.
#[derive(Clone, Copy)]
struct ViewingConditions {
    n: f32,
    aw: f32,
    nbb: f32,
    ncb: f32,
    c: f32,
    nc: f32,
    rgb_d: [f32; 3],
    fl: f32,
    z: f32,
}

/// Builds the default sRGB-like viewing conditions used by HCT.
fn viewing_conditions() -> ViewingConditions {
    let adapting_luminance = (200.0 / PI) * y_from_lstar(50.0) / 100.0;
    let r_w = WHITE_POINT[0] * 0.401_288 + WHITE_POINT[1] * 0.650_173 - WHITE_POINT[2] * 0.051_461;
    let g_w = -WHITE_POINT[0] * 0.250_268 + WHITE_POINT[1] * 1.204_414 + WHITE_POINT[2] * 0.045_854;
    let b_w = -WHITE_POINT[0] * 0.002_079 + WHITE_POINT[1] * 0.048_952 + WHITE_POINT[2] * 0.953_127;

    let f = 0.8 + 2.0 / 10.0;
    let c = if f >= 0.9 {
        lerp(0.59, 0.69, (f - 0.9) * 10.0)
    } else {
        lerp(0.525, 0.59, (f - 0.8) * 10.0)
    };
    let d = f * (1.0 - (1.0 / 3.6) * expf((-adapting_luminance - 42.0) / 92.0));
    let d = d.clamp(0.0, 1.0);
    let nc = f;
    let rgb_d = [
        d * (100.0 / r_w) + 1.0 - d,
        d * (100.0 / g_w) + 1.0 - d,
        d * (100.0 / b_w) + 1.0 - d,
    ];

    let k = 1.0 / (5.0 * adapting_luminance + 1.0);
    let k4 = k * k * k * k;
    let k4f = 1.0 - k4;
    let fl = k4 * adapting_luminance + 0.1 * k4f * k4f * cbrtf(5.0 * adapting_luminance);
    let n = y_from_lstar(50.0) / WHITE_POINT[1];
    let z = 1.48 + sqrtf(n);
    let nbb = 0.725 / powf(n, 0.2);
    let ncb = nbb;

    let response = |component: f32| {
        let af = powf((fl * component) / 100.0, 0.42);
        400.0 * af / (af + 27.13)
    };
    let aw = (2.0 * response(rgb_d[0] * r_w)
        + response(rgb_d[1] * g_w)
        + 0.05 * response(rgb_d[2] * b_w))
        * nbb;

    ViewingConditions {
        n,
        aw,
        nbb,
        ncb,
        c,
        nc,
        rgb_d,
        fl,
        z,
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// CAM16 post-adaptation nonlinear response for a chromatic adaptation value.
fn forward_response(component: f32, fl: f32) -> f32 {
    let af = powf(fl * fabsf(component) / 100.0, 0.42);
    let response = 400.0 * af / (af + 27.13);
    if component < 0.0 { -response } else { response }
}

/// Measures CAM16 hue (degrees) and chroma from linear RGB.
fn cam16_hue_chroma(linear: [f32; 3]) -> (f32, f32) {
    let xyz = xyz_from_linear(linear);
    let r = 0.401_288 * xyz[0] + 0.650_173 * xyz[1] - 0.051_461 * xyz[2];
    let g = -0.250_268 * xyz[0] + 1.204_414 * xyz[1] + 0.045_854 * xyz[2];
    let b = -0.002_079 * xyz[0] + 0.048_952 * xyz[1] + 0.953_127 * xyz[2];

    let vc = viewing_conditions();
    let r_a = forward_response(vc.rgb_d[0] * r, vc.fl);
    let g_a = forward_response(vc.rgb_d[1] * g, vc.fl);
    let b_a = forward_response(vc.rgb_d[2] * b, vc.fl);

    let a = r_a - 12.0 * g_a / 11.0 + b_a / 11.0;
    let b = (r_a + g_a - 2.0 * b_a) / 9.0;
    let u = (20.0 * r_a + 20.0 * g_a + 21.0 * b_a) / 20.0;
    let p2 = (40.0 * r_a + 20.0 * g_a + b_a) / 20.0;
    let ac = p2 * vc.nbb;

    let hue = normalize_hue(atan2f(b, a) * (180.0 / PI));
    let hue_rad = hue * (PI / 180.0);
    let e_hue = 0.25 * (cosf(hue_rad + 2.0) + 3.8);
    let p1 = (50_000.0 / 13.0) * e_hue * vc.nc * vc.ncb;
    let t = p1 * sqrtf(a * a + b * b) / (u + 0.305);
    let alpha = powf(t, 0.9) * powf(1.64 - powf(0.29, vc.n), 0.73);
    let j = if ac > 0.0 {
        100.0 * powf(ac / vc.aw, vc.c * vc.z)
    } else {
        0.0
    };
    let chroma = alpha * sqrtf((j / 100.0).max(0.0));
    (hue, chroma)
}

// ---------------------------------------------------------------------------
// HCT gamut solver (port of material-color-utilities' HctSolver)
// ---------------------------------------------------------------------------

/// Linear RGB -> fl * rgbD * cone response (scaled discount).
const SCALED_DISCOUNT_FROM_LINRGB: [[f32; 3]; 3] = [
    [0.0012008336, 0.0023896946, 0.00027957428],
    [0.0005891087, 0.0029785503, 0.0003270666],
    [0.000101466925, 0.00053642143, 0.0032979401],
];

/// Inverse of the matrix above.
const LINRGB_FROM_SCALED_DISCOUNT: [[f32; 3]; 3] = [
    [1373.2198, -1100.4252, -7.2786813],
    [-271.81598, 559.658, -32.460476],
    [1.9622899, -57.173813, 308.72333],
];

const Y_FROM_LINRGB: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Linear-RGB coordinates where an 8-bit sRGB channel rounds to `m + 0.5`.
///
/// Snapping gamut-boundary bisection to these planes makes the solver return
/// the same 8-bit colors as material-color-utilities.
const CRITICAL_PLANES: [f32; 255] = [
    0.015176349,
    0.04552905,
    0.07588175,
    0.106234446,
    0.13658714,
    0.16693984,
    0.19729254,
    0.22764523,
    0.25799793,
    0.28835064,
    0.3188301,
    0.35092592,
    0.3848315,
    0.4205748,
    0.4581833,
    0.49768373,
    0.53910244,
    0.58246505,
    0.62779695,
    0.67512274,
    0.72446686,
    0.77585304,
    0.8293049,
    0.8848453,
    0.9424971,
    1.0022825,
    1.0642236,
    1.1283422,
    1.1946592,
    1.263196,
    1.3339732,
    1.4070112,
    1.4823303,
    1.5599504,
    1.6398909,
    1.7221717,
    1.8068115,
    1.8938295,
    1.9832443,
    2.0750744,
    2.1693382,
    2.266054,
    2.365239,
    2.4669116,
    2.5710888,
    2.6777883,
    2.7870271,
    2.898822,
    3.0131903,
    3.1301482,
    3.2497122,
    3.371899,
    3.4967241,
    3.6242044,
    3.7543552,
    3.8871925,
    4.022732,
    4.160989,
    4.3019786,
    4.4457164,
    4.5922174,
    4.7414966,
    4.8935685,
    5.0484486,
    5.2061505,
    5.3666897,
    5.5300803,
    5.6963363,
    5.865472,
    6.0375013,
    6.2124386,
    6.3902974,
    6.5710917,
    6.754835,
    6.941541,
    7.1312237,
    7.3238955,
    7.5195704,
    7.7182617,
    7.919982,
    8.124744,
    8.332562,
    8.543448,
    8.757416,
    8.974477,
    9.194644,
    9.41793,
    9.644348,
    9.873909,
    10.106627,
    10.342513,
    10.58158,
    10.82384,
    11.069304,
    11.3179865,
    11.569897,
    11.825048,
    12.083452,
    12.34512,
    12.610064,
    12.878296,
    13.149826,
    13.424667,
    13.70283,
    13.984327,
    14.269169,
    14.557366,
    14.84893,
    15.143873,
    15.442205,
    15.743938,
    16.049082,
    16.357649,
    16.66965,
    16.985094,
    17.303991,
    17.626356,
    17.952198,
    18.281525,
    18.61435,
    18.950684,
    19.290535,
    19.633915,
    19.980835,
    20.331305,
    20.685333,
    21.042934,
    21.404114,
    21.768885,
    22.137257,
    22.50924,
    22.884842,
    23.264076,
    23.646952,
    24.033478,
    24.423664,
    24.81752,
    25.215057,
    25.616285,
    26.021212,
    26.429848,
    26.842203,
    27.258287,
    27.67811,
    28.10168,
    28.529009,
    28.960102,
    29.394974,
    29.83363,
    30.27608,
    30.722336,
    31.172403,
    31.626295,
    32.08402,
    32.545586,
    33.010998,
    33.480274,
    33.95342,
    34.43044,
    34.911346,
    35.39615,
    35.884857,
    36.37748,
    36.874023,
    37.374496,
    37.878914,
    38.387276,
    38.8996,
    39.41589,
    39.936153,
    40.4604,
    40.98864,
    41.52088,
    42.057137,
    42.597404,
    43.1417,
    43.690037,
    44.242413,
    44.79884,
    45.359333,
    45.923893,
    46.49253,
    47.065254,
    47.64207,
    48.222992,
    48.808025,
    49.397175,
    49.990456,
    50.58787,
    51.18943,
    51.795143,
    52.405014,
    53.019054,
    53.63727,
    54.259674,
    54.88627,
    55.517063,
    56.15207,
    56.79129,
    57.434734,
    58.082413,
    58.734333,
    59.3905,
    60.050922,
    60.71561,
    61.38457,
    62.05781,
    62.73534,
    63.417164,
    64.10329,
    64.793724,
    65.48848,
    66.18756,
    66.89098,
    67.59874,
    68.310844,
    69.027306,
    69.74814,
    70.473335,
    71.20292,
    71.93688,
    72.67524,
    73.41801,
    74.16518,
    74.91677,
    75.67278,
    76.43323,
    77.19811,
    77.967445,
    78.74123,
    79.51948,
    80.30219,
    81.08938,
    81.88106,
    82.677216,
    83.47788,
    84.28305,
    85.09273,
    85.90693,
    86.72565,
    87.548904,
    88.37671,
    89.20905,
    90.04596,
    90.88742,
    91.73345,
    92.58406,
    93.439255,
    94.29904,
    95.16342,
    96.0324,
    96.906,
    97.78421,
    98.66705,
    99.55453,
];

const BAD_VERTEX: [f32; 3] = [-1.0, -1.0, -1.0];

/// Sanitizes an angle in radians for cyclic comparisons.
fn sanitize_radians(angle: f32) -> f32 {
    let mut angle = (angle + PI * 8.0) % (PI * 2.0);
    if angle < 0.0 {
        angle += PI * 2.0;
    }
    angle
}

/// Maps 0..100 linear RGB to the unrounded 0..255 sRGB channel value.
fn true_delinearized(component: f32) -> f32 {
    let normalized = component / 100.0;
    let delinearized = if normalized <= 0.003_130_8 {
        normalized * 12.92
    } else {
        1.055 * powf(normalized, 1.0 / 2.4) - 0.055
    };
    delinearized * 255.0
}

/// CAM16 chromatic adaptation in the solver's scaled-discount space.
fn chromatic_adaptation(component: f32) -> f32 {
    let af = powf(fabsf(component), 0.42);
    let response = 400.0 * af / (af + 27.13);
    if component < 0.0 { -response } else { response }
}

fn inverse_chromatic_adaptation(adapted: f32) -> f32 {
    if !adapted.is_finite() {
        return 0.0;
    }
    // Keep the denominator positive even for extreme intermediate values.
    let magnitude = fabsf(adapted).min(399.0);
    let base = 27.13 * magnitude / (400.0 - magnitude);
    let value = powf(base, 1.0 / 0.42);
    if adapted < 0.0 { -value } else { value }
}

/// CAM16 hue (radians) of a linear RGB color.
fn hue_of(linear: [f32; 3]) -> f32 {
    let scaled = matmul3(linear, SCALED_DISCOUNT_FROM_LINRGB);
    let r_a = chromatic_adaptation(scaled[0]);
    let g_a = chromatic_adaptation(scaled[1]);
    let b_a = chromatic_adaptation(scaled[2]);
    let a = r_a - 12.0 * g_a / 11.0 + b_a / 11.0;
    let b = (r_a + g_a - 2.0 * b_a) / 9.0;
    atan2f(b, a)
}

fn are_in_cyclic_order(a: f32, b: f32, c: f32) -> bool {
    sanitize_radians(b - a) < sanitize_radians(c - a)
}

fn intercept(source: f32, mid: f32, target: f32) -> f32 {
    (mid - source) / (target - source)
}

fn lerp_point(source: [f32; 3], t: f32, target: [f32; 3]) -> [f32; 3] {
    [
        source[0] + (target[0] - source[0]) * t,
        source[1] + (target[1] - source[1]) * t,
        source[2] + (target[2] - source[2]) * t,
    ]
}

/// Moves `source` towards `target` until `axis` reaches `coordinate`.
fn set_coordinate(source: [f32; 3], coordinate: f32, target: [f32; 3], axis: usize) -> [f32; 3] {
    let t = intercept(source[axis], coordinate, target[axis]);
    lerp_point(source, t, target)
}

fn is_bounded(x: f32) -> bool {
    (0.0..=100.0).contains(&x)
}

/// Returns the `n`th vertex of the intersection of the `y` plane and the RGB
/// cube, or `BAD_VERTEX` when that candidate lies outside the cube.
fn nth_vertex(y: f32, n: usize) -> [f32; 3] {
    let [k_r, k_g, k_b] = Y_FROM_LINRGB;
    let coord_a = if n % 4 <= 1 { 0.0 } else { 100.0 };
    let coord_b = if n.is_multiple_of(2) { 0.0 } else { 100.0 };
    if n < 4 {
        let (g, b) = (coord_a, coord_b);
        let r = (y - g * k_g - b * k_b) / k_r;
        if is_bounded(r) { [r, g, b] } else { BAD_VERTEX }
    } else if n < 8 {
        let (b, r) = (coord_a, coord_b);
        let g = (y - r * k_r - b * k_b) / k_g;
        if is_bounded(g) { [r, g, b] } else { BAD_VERTEX }
    } else {
        let (r, g) = (coord_a, coord_b);
        let b = (y - r * k_r - g * k_g) / k_b;
        if is_bounded(b) { [r, g, b] } else { BAD_VERTEX }
    }
}

/// Finds the cube-edge segment whose hues bracket the target hue.
fn bisect_to_segment(y: f32, target_hue: f32) -> ([f32; 3], [f32; 3]) {
    let mut left = BAD_VERTEX;
    let mut right = BAD_VERTEX;
    let mut left_hue = 0.0;
    let mut right_hue = 0.0;
    let mut initialized = false;
    let mut uncut = true;
    for n in 0..12 {
        let mid = nth_vertex(y, n);
        if mid[0] < 0.0 {
            continue;
        }
        let mid_hue = hue_of(mid);
        if !initialized {
            left = mid;
            right = mid;
            left_hue = mid_hue;
            right_hue = mid_hue;
            initialized = true;
            continue;
        }
        if uncut || are_in_cyclic_order(left_hue, mid_hue, right_hue) {
            uncut = false;
            if are_in_cyclic_order(left_hue, target_hue, mid_hue) {
                right = mid;
                right_hue = mid_hue;
            } else {
                left = mid;
                left_hue = mid_hue;
            }
        }
    }
    (left, right)
}

fn midpoint(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        (a[2] + b[2]) / 2.0,
    ]
}

fn critical_plane_below(x: f32) -> f32 {
    floorf(x - 0.5)
}

fn critical_plane_above(x: f32) -> f32 {
    ceilf(x - 0.5)
}

/// Safely indexes the critical-plane table, clamping out-of-range indices.
fn critical_plane(index: f32) -> f32 {
    let index = (index as i32).clamp(0, 254) as usize;
    CRITICAL_PLANES[index]
}

/// Finds the maximum-chroma in-gamut color at a given Y and hue.
fn bisect_to_limit(y: f32, target_hue: f32) -> [f32; 3] {
    let (mut left, mut right) = bisect_to_segment(y, target_hue);
    let mut left_hue = hue_of(left);
    for axis in 0..3 {
        if left[axis] == right[axis] {
            continue;
        }
        let (mut l_plane, mut r_plane) = if left[axis] < right[axis] {
            (
                critical_plane_below(true_delinearized(left[axis])),
                critical_plane_above(true_delinearized(right[axis])),
            )
        } else {
            (
                critical_plane_above(true_delinearized(left[axis])),
                critical_plane_below(true_delinearized(right[axis])),
            )
        };
        for _ in 0..8 {
            if (r_plane - l_plane).abs() <= 1.0 {
                break;
            }
            let m_plane = floorf((l_plane + r_plane) / 2.0);
            let mid = set_coordinate(left, critical_plane(m_plane), right, axis);
            let mid_hue = hue_of(mid);
            if are_in_cyclic_order(left_hue, target_hue, mid_hue) {
                right = mid;
                r_plane = m_plane;
            } else {
                left = mid;
                left_hue = mid_hue;
                l_plane = m_plane;
            }
        }
    }
    midpoint(left, right)
}

/// Tries the exact CAM16 inverse for the requested J/C/h.
///
/// Newton's method adjusts J until the resulting Y matches the tone target. If
/// the intermediate color falls outside the sRGB cube, returns `None` so the
/// caller can fall back to boundary bisection.
fn find_result_by_j(
    hue_radians: f32,
    chroma: f32,
    y: f32,
    vc: &ViewingConditions,
) -> Option<[f32; 3]> {
    let mut j = sqrtf(y) * 11.0;
    let t_inner = 1.0 / powf(1.64 - powf(0.29, vc.n), 0.73);
    let e_hue = 0.25 * (cosf(hue_radians + 2.0) + 3.8);
    let p1 = e_hue * (50_000.0 / 13.0) * vc.nc * vc.ncb;
    let h_sin = sinf(hue_radians);
    let h_cos = cosf(hue_radians);

    for iteration in 0..5 {
        if !j.is_finite() || j <= 0.0 {
            return None;
        }
        let j_normalized = j / 100.0;
        let alpha = if chroma <= 0.0 {
            0.0
        } else {
            chroma / sqrtf(j_normalized)
        };
        let t = powf(alpha * t_inner, 1.0 / 0.9);
        let ac = vc.aw * powf(j_normalized, 1.0 / (vc.c * vc.z));
        let p2 = ac / vc.nbb;

        let denominator = 23.0 * p1 + 11.0 * t * h_cos + 108.0 * t * h_sin;
        if !denominator.is_finite() || denominator == 0.0 {
            return None;
        }
        let gamma = 23.0 * (p2 + 0.305) * t / denominator;
        if !gamma.is_finite() {
            return None;
        }
        let a = gamma * h_cos;
        let b = gamma * h_sin;
        let r_a = (460.0 * p2 + 451.0 * a + 288.0 * b) / 1403.0;
        let g_a = (460.0 * p2 - 891.0 * a - 261.0 * b) / 1403.0;
        let b_a = (460.0 * p2 - 220.0 * a - 6300.0 * b) / 1403.0;

        let linear = matmul3(
            [
                inverse_chromatic_adaptation(r_a),
                inverse_chromatic_adaptation(g_a),
                inverse_chromatic_adaptation(b_a),
            ],
            LINRGB_FROM_SCALED_DISCOUNT,
        );
        if linear.iter().any(|channel| !channel.is_finite()) {
            return None;
        }
        if linear[0] < 0.0 || linear[1] < 0.0 || linear[2] < 0.0 {
            return None;
        }
        let fnj = Y_FROM_LINRGB[0] * linear[0]
            + Y_FROM_LINRGB[1] * linear[1]
            + Y_FROM_LINRGB[2] * linear[2];
        if !fnj.is_finite() || fnj <= 0.0 {
            return None;
        }
        if iteration == 4 || fabsf(fnj - y) < 0.002 {
            if linear[0] > 100.01 || linear[1] > 100.01 || linear[2] > 100.01 {
                return None;
            }
            return Some(linear);
        }
        j -= (fnj - y) * j / (2.0 * fnj);
    }
    None
}

/// Solves HCT to an opaque ARGB value, reducing chroma at constant hue/tone
/// when the request is outside the sRGB gamut.
fn solve_to_int(hue_degrees: f32, chroma: f32, lstar: f32) -> u32 {
    let hue = normalize_hue(hue_degrees);
    let chroma = sanitize_chroma(chroma);
    let tone = sanitize_tone(lstar);

    if chroma < 0.0001 || tone < 0.0001 || tone > 99.9999 {
        let gray = delinearized(y_from_lstar(tone)) as u32;
        return 0xFF00_0000 | (gray << 16) | (gray << 8) | gray;
    }

    let y = y_from_lstar(tone);
    let hue_radians = hue * (PI / 180.0);
    let vc = viewing_conditions();
    if let Some(linear) = find_result_by_j(hue_radians, chroma, y, &vc) {
        return argb_from_linear(linear);
    }
    argb_from_linear(bisect_to_limit(y, hue_radians))
}

// ---------------------------------------------------------------------------
// Input sanitizing
// ---------------------------------------------------------------------------

/// Wraps a hue into `[0, 360)`, mapping non-finite values to zero.
fn normalize_hue(hue: f32) -> f32 {
    if !hue.is_finite() {
        return 0.0;
    }
    let mut wrapped = hue % 360.0;
    if wrapped < 0.0 {
        wrapped += 360.0;
    }
    if wrapped >= 360.0 {
        wrapped -= 360.0;
    }
    if wrapped == 0.0 { 0.0 } else { wrapped }
}

/// Keeps chroma finite and non-negative; 1000 is far beyond the sRGB gamut and
/// only exists to keep intermediate math finite for absurd requests.
fn sanitize_chroma(chroma: f32) -> f32 {
    if chroma.is_nan() {
        0.0
    } else if chroma == f32::INFINITY {
        1000.0
    } else if chroma == f32::NEG_INFINITY {
        0.0
    } else {
        chroma.clamp(0.0, 1000.0)
    }
}

fn sanitize_tone(tone: f32) -> f32 {
    if tone.is_nan() {
        0.0
    } else if tone == f32::INFINITY {
        100.0
    } else if tone == f32::NEG_INFINITY {
        0.0
    } else {
        tone.clamp(0.0, 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel_delta(a: u32, b: u32) -> u32 {
        let dr = ((a >> 16) & 0xFF).abs_diff((b >> 16) & 0xFF);
        let dg = ((a >> 8) & 0xFF).abs_diff((b >> 8) & 0xFF);
        let db = (a & 0xFF).abs_diff(b & 0xFF);
        dr.max(dg).max(db)
    }

    fn hue_distance(a: f32, b: f32) -> f32 {
        let d = (a - b).abs() % 360.0;
        d.min(360.0 - d)
    }

    #[test]
    fn reference_hct_values() {
        let cases = [
            (0xFFFF_0000, 27.4, 113.4, 53.2),
            (0xFF00_FF00, 142.1, 108.4, 87.7),
            (0xFF00_00FF, 282.8, 87.2, 32.3),
        ];
        for (argb, hue, chroma, tone) in cases {
            let hct = Hct::from_argb(argb);
            assert!(
                (hct.hue - hue).abs() <= 1.5,
                "{argb:08X} hue {} != {hue}",
                hct.hue
            );
            assert!(
                (hct.chroma - chroma).abs() <= 1.5,
                "{argb:08X} chroma {} != {chroma}",
                hct.chroma
            );
            assert!(
                (hct.tone - tone).abs() <= 0.5,
                "{argb:08X} tone {} != {tone}",
                hct.tone
            );
        }

        let white = Hct::from_argb(0xFFFF_FFFF);
        assert!((white.tone - 100.0).abs() <= 0.5);
        assert!(white.chroma < 3.0, "white chroma {}", white.chroma);

        let black = Hct::from_argb(0xFF00_0000);
        assert!(black.tone.abs() <= 0.5);
        assert!(black.chroma < 0.5);

        // Alpha is ignored.
        assert_eq!(Hct::from_argb(0x00FF_0000), Hct::from_argb(0xFFFF_0000));
    }

    #[test]
    fn hct_round_trips_in_gamut_colors() {
        let seeds = [
            0x00C6_6B27,
            0xFF1A_73E8,
            0xFF7A_5900,
            0xFFFF_FFFF,
            0xFF00_0000,
            0xFF80_8080,
            0xFF40_4040,
            0xFF67_50A4,
        ];
        for seed in seeds {
            let hct = Hct::from_argb(seed);
            let output = hct.to_argb();
            assert!(
                channel_delta(seed, output) <= 2,
                "{seed:08X} -> {output:08X} (hct {hct:?})"
            );

            let remeasured = Hct::from_argb(output);
            assert!(
                hue_distance(hct.hue, remeasured.hue) <= 2.0,
                "{seed:08X} hue {} -> {}",
                hct.hue,
                remeasured.hue
            );
            assert!(
                (hct.tone - remeasured.tone).abs() <= 0.5,
                "{seed:08X} tone {} -> {}",
                hct.tone,
                remeasured.tone
            );
            assert!(
                (hct.chroma - remeasured.chroma).abs() <= 2.0,
                "{seed:08X} chroma {} -> {}",
                hct.chroma,
                remeasured.chroma
            );
        }
    }

    #[test]
    fn rgb_grid_round_trips() {
        for r in (0..=255_u32).step_by(17) {
            for g in (0..=255_u32).step_by(17) {
                for b in (0..=255_u32).step_by(17) {
                    let seed = 0xFF00_0000 | (r << 16) | (g << 8) | b;
                    let hct = Hct::from_argb(seed);
                    let output = hct.to_argb();
                    assert!(
                        channel_delta(seed, output) <= 2,
                        "{seed:08X} -> {output:08X} (hct {hct:?})"
                    );
                }
            }
        }
    }

    #[test]
    fn requested_hct_targets_are_preserved_when_in_gamut() {
        for hue in (0..360_u32).step_by(30) {
            for chroma in [10.0, 20.0] {
                // 8-bit output quantization moves hue more at low chroma.
                let hue_tolerance = if chroma < 15.0 { 4.5 } else { 2.0 };
                for tone in [20.0, 50.0, 80.0] {
                    let request = Hct::from_hct(hue as f32, chroma, tone);
                    assert!(
                        hue_distance(request.hue, hue as f32) <= hue_tolerance,
                        "hue {} -> {} (c {}, t {})",
                        hue,
                        request.hue,
                        chroma,
                        tone
                    );
                    assert!(
                        (request.chroma - chroma).abs() <= 2.0,
                        "chroma {} -> {} (h {}, t {})",
                        chroma,
                        request.chroma,
                        hue,
                        tone
                    );
                    assert!(
                        (request.tone - tone).abs() <= 1.0,
                        "tone {} -> {} (h {}, c {})",
                        tone,
                        request.tone,
                        hue,
                        chroma
                    );
                }
            }
        }
    }

    #[test]
    fn out_of_gamut_chroma_is_reduced() {
        let requested_chroma = 200.0;
        let mapped = Hct::from_hct(27.0, requested_chroma, 50.0);
        assert!(mapped.chroma < requested_chroma);
        assert!(
            mapped.chroma > 50.0,
            "chroma collapsed to {}",
            mapped.chroma
        );
        assert!(
            (mapped.tone - 50.0).abs() <= 1.0,
            "tone drifted to {}",
            mapped.tone
        );
        assert!(
            hue_distance(mapped.hue, 27.0) <= 2.0,
            "hue drifted to {}",
            mapped.hue
        );

        // Absurd requests still terminate and stay in gamut.
        let extreme = Hct::from_hct(27.0, f32::MAX, 50.0);
        assert!(extreme.chroma.is_finite());
        assert!((extreme.tone - 50.0).abs() <= 1.0);
    }

    #[test]
    fn relative_luminance_and_contrast() {
        assert!((relative_luminance(0xFFFF_FFFF) - 1.0).abs() < 1e-4);
        assert!(relative_luminance(0xFF00_0000).abs() < 1e-6);
        assert!((contrast_ratio(0xFF00_0000, 0xFFFF_FFFF) - 21.0).abs() < 0.05);
        assert!((contrast_ratio(0xFFC6_6B27, 0xFFC6_6B27) - 1.0).abs() < 1e-6);
        assert!(
            relative_luminance(0xFF00_FF00) > relative_luminance(0xFFFF_0000),
            "green should be lighter than red"
        );
    }

    #[test]
    fn tone_controls_luminance() {
        let dark = argb_from_hct(27.0, 40.0, 20.0);
        let light = argb_from_hct(27.0, 40.0, 80.0);
        assert!(relative_luminance(dark) < relative_luminance(light));
        assert!(lstar_from_argb(dark) < lstar_from_argb(light));
        assert!((lstar_from_argb(dark) - 20.0).abs() <= 1.0);
        assert!((lstar_from_argb(light) - 80.0).abs() <= 1.0);

        let gray = argb_from_hct(0.0, 0.0, 50.0);
        let r = (gray >> 16) & 0xFF;
        let g = (gray >> 8) & 0xFF;
        let b = gray & 0xFF;
        assert_eq!(r, g);
        assert_eq!(g, b);
        assert!((lstar_from_argb(gray) - 50.0).abs() <= 1.0);
    }

    #[test]
    fn invalid_inputs_are_sanitized() {
        let inputs = [
            (f32::NAN, f32::NAN, f32::NAN),
            (f32::INFINITY, f32::INFINITY, f32::INFINITY),
            (f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
            (-90.0, -5.0, 150.0),
            (720.0, 1.0e9, -10.0),
            (370.0, 20.0, 50.0),
        ];
        for (hue, chroma, tone) in inputs {
            let argb = argb_from_hct(hue, chroma, tone);
            let hct = Hct::from_hct(hue, chroma, tone);
            let _ = argb;
            assert!(hct.hue.is_finite() && (0.0..360.0).contains(&hct.hue));
            assert!(hct.chroma.is_finite() && hct.chroma >= 0.0);
            assert!(hct.tone.is_finite() && (0.0..=100.0).contains(&hct.tone));
        }

        let wrapped = Hct::from_hct(370.0, 20.0, 50.0);
        assert!(
            hue_distance(wrapped.hue, 10.0) <= 2.0,
            "wrapped hue {}",
            wrapped.hue
        );
    }
}
