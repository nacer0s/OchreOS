//! Forma design-system foundations for OchreOS.
//!
//! This crate is `no_std` at runtime so the Forma shell can use the same
//! color, shape, typography, and motion primitives as host-side tests. It
//! deliberately has no rendering backend: the display runtime owns pixels.
//!
//! Color conversion follows the Material color utilities HCT model (CAM16
//! hue/chroma plus L* tone). Shapes are normalized outlines; motion uses the
//! Material 3 Expressive spring model.

#![cfg_attr(not(test), no_std)]

pub mod color;
pub mod font;
pub mod motion;
pub mod palette;
pub mod shape;

/// Ochre seed color used by the default Forma theme (`#C66B27`).
pub const OCHRE_SEED: u32 = 0x00C6_6B27;

/// Version string exposed for shell diagnostics.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
