//! OchreOS display and input foundation primitives.
//!
//! This crate deliberately starts with host-testable discovery/event/framebuffer
//! models. Linux `/dev/dri`, `/sys/class/drm`, and evdev syscalls are separate
//! runtime integrations rather than host assumptions.

pub const EV_SYN: u16 = 0x00;
pub const EV_KEY: u16 = 0x01;
pub const EV_REL: u16 = 0x02;
pub const EV_ABS: u16 = 0x03;

pub const SYN_REPORT: u16 = 0;
pub const REL_X: u16 = 0;
pub const REL_Y: u16 = 1;
pub const ABS_X: u16 = 0;
pub const ABS_Y: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrmSysfsLink {
    pub card_index: u8,
}

pub fn classify_drm_sysfs_name(name: &str) -> Option<DisplayBackend> {
    if name.contains("virtio") || name.contains("virtio_gpu") {
        Some(DisplayBackend::VirtioGpu)
    } else if name.contains("simpledrm") || name.contains("simple-drm") {
        Some(DisplayBackend::SimpleDrm)
    } else if name.contains("i915") {
        Some(DisplayBackend::IntelI915)
    } else if name.contains("xe") {
        Some(DisplayBackend::IntelXe)
    } else {
        None
    }
}

pub fn parse_card_index(name: &str) -> Option<u8> {
    name.strip_prefix("card")?.parse().ok()
}

pub fn parse_event_index(name: &str) -> Option<u8> {
    name.strip_prefix("event")?.parse().ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayBackend {
    VirtioGpu,
    SimpleDrm,
    IntelI915,
    IntelXe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayDevice {
    pub backend: DisplayBackend,
    pub card_index: u8,
    pub mode: Option<DisplayMode>,
}

impl DisplayDevice {
    pub const fn preferred_mode(self) -> Option<DisplayMode> {
        self.mode
    }
}

pub fn select_display_backend(devices: &[DisplayDevice]) -> Option<DisplayDevice> {
    for device in devices {
        if matches!(device.backend, DisplayBackend::VirtioGpu) {
            return Some(*device);
        }
    }
    for device in devices {
        if matches!(device.backend, DisplayBackend::SimpleDrm) {
            return Some(*device);
        }
    }
    for device in devices {
        if matches!(
            device.backend,
            DisplayBackend::IntelI915 | DisplayBackend::IntelXe
        ) {
            return Some(*device);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    Key { code: u16, value: i32 },
    Relative { axis: u16, value: i32 },
    Absolute { axis: u16, value: i32 },
    Synchronize,
    Unknown,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EvdevPacket {
    pub type_id: u16,
    pub code: u16,
    pub value: i32,
}

pub fn decode_evdev(packet: EvdevPacket) -> InputEvent {
    match packet.type_id {
        EV_SYN if packet.code == SYN_REPORT => InputEvent::Synchronize,
        EV_KEY => InputEvent::Key {
            code: packet.code,
            value: packet.value,
        },
        EV_REL => InputEvent::Relative {
            axis: packet.code,
            value: packet.value,
        },
        EV_ABS => InputEvent::Absolute {
            axis: packet.code,
            value: packet.value,
        },
        _ => InputEvent::Unknown,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoftwareFramebuffer {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}

impl SoftwareFramebuffer {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let length = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?;
        Some(Self {
            width,
            height,
            pixels: vec![0; length],
        })
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        &mut self.pixels
    }

    pub fn fill(&mut self, argb: u32) {
        self.pixels.fill(argb);
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, argb: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let index = (y * self.width + x) as usize;
        self.pixels[index] = argb;
    }

    pub fn fill_rect(&mut self, x: u32, y: u32, width: u32, height: u32, argb: u32) {
        let right = x.saturating_add(width).min(self.width);
        let bottom = y.saturating_add(height).min(self.height);
        if x >= right || y >= bottom {
            return;
        }
        for row in y..bottom {
            let start = (row * self.width + x) as usize;
            let end = (row * self.width + right) as usize;
            self.pixels[start..end].fill(argb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_virtio_gpu_in_qemu() {
        let devices = [
            DisplayDevice {
                backend: DisplayBackend::IntelI915,
                card_index: 1,
                mode: Some(DisplayMode {
                    width: 1920,
                    height: 1080,
                }),
            },
            DisplayDevice {
                backend: DisplayBackend::VirtioGpu,
                card_index: 0,
                mode: Some(DisplayMode {
                    width: 1024,
                    height: 768,
                }),
            },
        ];
        assert_eq!(
            select_display_backend(&devices).unwrap().backend,
            DisplayBackend::VirtioGpu
        );
    }

    #[test]
    fn classifies_drm_sysfs_names() {
        assert_eq!(
            classify_drm_sysfs_name("virtio_gpu-card0"),
            Some(DisplayBackend::VirtioGpu)
        );
        assert_eq!(
            classify_drm_sysfs_name("simpledrm-card1"),
            Some(DisplayBackend::SimpleDrm)
        );
        assert_eq!(
            classify_drm_sysfs_name("i915-card2"),
            Some(DisplayBackend::IntelI915)
        );
        assert_eq!(
            classify_drm_sysfs_name("xe-card3"),
            Some(DisplayBackend::IntelXe)
        );
        assert_eq!(classify_drm_sysfs_name("unknown-card4"), None);
    }

    #[test]
    fn parses_drm_and_evdev_indices() {
        assert_eq!(parse_card_index("card0"), Some(0));
        assert_eq!(parse_card_index("renderD128"), None);
        assert_eq!(parse_event_index("event7"), Some(7));
        assert_eq!(parse_event_index("mouse0"), None);
    }

    #[test]
    fn decodes_relative_and_keyboard_events() {
        assert_eq!(
            decode_evdev(EvdevPacket {
                type_id: EV_REL,
                code: REL_X,
                value: 4
            }),
            InputEvent::Relative {
                axis: REL_X,
                value: 4
            }
        );
        assert_eq!(
            decode_evdev(EvdevPacket {
                type_id: EV_KEY,
                code: 30,
                value: 1
            }),
            InputEvent::Key { code: 30, value: 1 }
        );
        assert_eq!(
            decode_evdev(EvdevPacket {
                type_id: EV_SYN,
                code: SYN_REPORT,
                value: 0
            }),
            InputEvent::Synchronize
        );
    }

    #[test]
    fn framebuffer_fill_rect_is_clipped() {
        let mut framebuffer = SoftwareFramebuffer::new(10, 10).unwrap();
        framebuffer.fill_rect(8, 8, 8, 8, 0xff123456);
        assert_eq!(framebuffer.pixels()[88..90], [0xff123456, 0xff123456]);
        assert_eq!(framebuffer.pixels()[98..100], [0xff123456, 0xff123456]);
    }
}
