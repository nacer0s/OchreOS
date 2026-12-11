use ochre_display::{
    DisplayBackend, DisplayDevice, DisplayMode, SoftwareFramebuffer, classify_drm_sysfs_name,
    parse_card_index, parse_event_index, select_display_backend,
};

fn inspect_sysfs_directory(path: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(card) = parse_card_index(&name) {
            let mut backend = classify_drm_sysfs_name(&name);
            let driver_link = path.join(name.as_ref()).join("device/driver");
            if let Ok(target) = std::fs::read_link(&driver_link)
                && let Some(driver) = target.file_name()
            {
                backend = classify_drm_sysfs_name(&driver.to_string_lossy());
            }
            println!("OchreOS sysfs display: card{} {:?}", card, backend);
        } else if let Some(event) = parse_event_index(&name) {
            println!("OchreOS sysfs input: event{}", event);
        }
    }
}

fn argb_rgb(pixel: u32) -> (u8, u8, u8) {
    (
        ((pixel >> 16) & 0xff) as u8,
        ((pixel >> 8) & 0xff) as u8,
        (pixel & 0xff) as u8,
    )
}

fn main() {
    inspect_sysfs_directory(std::path::Path::new("/sys/class/drm"));
    inspect_sysfs_directory(std::path::Path::new("/sys/class/input"));

    let devices = [
        DisplayDevice {
            backend: DisplayBackend::VirtioGpu,
            card_index: 0,
            mode: Some(DisplayMode {
                width: 1024,
                height: 768,
            }),
        },
        DisplayDevice {
            backend: DisplayBackend::IntelI915,
            card_index: 1,
            mode: Some(DisplayMode {
                width: 1920,
                height: 1080,
            }),
        },
    ];

    let selected = select_display_backend(&devices).expect("display backend found");
    let mode = selected.preferred_mode().unwrap_or(DisplayMode {
        width: 1024,
        height: 768,
    });
    let mut framebuffer = SoftwareFramebuffer::new(mode.width, mode.height)
        .unwrap_or_else(|| SoftwareFramebuffer::new(1024, 768).expect("fallback framebuffer"));

    framebuffer.fill(0xff241f1a);
    framebuffer.fill_rect(0, 0, mode.width, 96, 0xff925329);
    framebuffer.fill_rect(96, 160, mode.width - 192, mode.height - 320, 0xffffdcc5);
    framebuffer.fill_rect(
        mode.width / 2 - 64,
        mode.height / 2 - 64,
        128,
        128,
        0xff596d3b,
    );

    println!(
        "OchreOS display: {:?}, card{}, {}x{}",
        selected.backend, selected.card_index, mode.width, mode.height
    );
    println!("P3");
    println!(
        "{} {}",
        framebuffer.width().min(64),
        framebuffer.height().min(48)
    );
    println!("255");

    let x_step = (mode.width / framebuffer.width().min(64)).max(1);
    let y_step = (mode.height / framebuffer.height().min(48)).max(1);
    for y in (0..mode.height).step_by(y_step as usize).take(48) {
        for x in (0..mode.width).step_by(x_step as usize).take(64) {
            let (r, g, b) = argb_rgb(
                framebuffer.pixels()
                    [((y * mode.width + x) as usize).min(framebuffer.pixels().len() - 1)],
            );
            print!("{r} {g} {b} ");
        }
        println!();
    }
}
