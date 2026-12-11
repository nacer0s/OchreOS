use std::env;
use std::fs::{self, File};
use std::io::{self, BufWriter, Seek, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use ochre_image::write_initramfs;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("initramfs") => {
            let mut init = None;
            let mut service = None;
            let mut uname = None;
            let mut cat = None;
            let mut display_runtime = None;
            let mut output = None;
            while let Some(argument) = args.next() {
                match argument.as_str() {
                    "--init" => init = args.next().map(PathBuf::from),
                    "--service" => service = args.next().map(PathBuf::from),
                    "--uname" => uname = args.next().map(PathBuf::from),
                    "--cat" => cat = args.next().map(PathBuf::from),
                    "--display-runtime" => display_runtime = args.next().map(PathBuf::from),
                    "--output" => output = args.next().map(PathBuf::from),
                    other => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("unknown argument `{other}`"),
                        ));
                    }
                }
            }
            let init = init.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --init <binary>")
            })?;
            let service = service.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --service <binary>")
            })?;
            let uname = uname.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --uname <binary>")
            })?;
            let cat = cat.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --cat <binary>")
            })?;
            let display_runtime = display_runtime.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "missing --display-runtime <binary>",
                )
            })?;
            let output = output.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --output <archive>")
            })?;
            package_initramfs(&init, &service, &uname, &cat, &display_runtime, &output)
        }
        Some("iso") => {
            let mut kernel = None;
            let mut initramfs = None;
            let mut output = None;
            while let Some(argument) = args.next() {
                match argument.as_str() {
                    "--kernel" => kernel = args.next().map(PathBuf::from),
                    "--initramfs" => initramfs = args.next().map(PathBuf::from),
                    "--output" => output = args.next().map(PathBuf::from),
                    other => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("unknown argument `{other}`"),
                        ));
                    }
                }
            }
            let kernel = kernel.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --kernel <bzImage>")
            })?;
            let initramfs = initramfs.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --initramfs <cpio>")
            })?;
            let output = output.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --output <iso>")
            })?;
            package_iso(&kernel, &initramfs, &output)
        }
        Some("usb") => {
            let mut kernel = None;
            let mut initramfs = None;
            let mut output = None;
            while let Some(argument) = args.next() {
                match argument.as_str() {
                    "--kernel" => kernel = args.next().map(PathBuf::from),
                    "--initramfs" => initramfs = args.next().map(PathBuf::from),
                    "--output" => output = args.next().map(PathBuf::from),
                    other => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("unknown argument `{other}`"),
                        ));
                    }
                }
            }
            let kernel = kernel.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --kernel <bzImage>")
            })?;
            let initramfs = initramfs.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --initramfs <cpio>")
            })?;
            let output = output.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --output <image>")
            })?;
            package_usb(&kernel, &initramfs, &output)
        }
        Some("help") | Some("--help") | Some("-h") | None => {
            print_help();
            Ok(())
        }
        Some(command) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unknown command `{command}`"),
        )),
    }
}

fn package_initramfs(
    init_path: &PathBuf,
    service_path: &PathBuf,
    uname_path: &PathBuf,
    cat_path: &PathBuf,
    display_runtime_path: &PathBuf,
    output_path: &PathBuf,
) -> io::Result<()> {
    let init_binary = fs::read(init_path)?;
    let service_binary = fs::read(service_path)?;
    let uname_binary = fs::read(uname_path)?;
    let cat_binary = fs::read(cat_path)?;
    let display_runtime_binary = fs::read(display_runtime_path)?;
    if let Some(parent) = output_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let output = File::create(output_path)?;
    let mut writer = BufWriter::new(output);
    write_initramfs(
        &mut writer,
        &init_binary,
        &service_binary,
        &uname_binary,
        &cat_binary,
        &display_runtime_binary,
    )?;
    writer.flush()?;
    println!(
        "Wrote init ({} bytes), service ({} bytes), uname ({} bytes), cat ({} bytes), and display ({} bytes) to {}",
        init_binary.len(),
        service_binary.len(),
        uname_binary.len(),
        cat_binary.len(),
        display_runtime_binary.len(),
        output_path.display()
    );
    Ok(())
}

fn package_iso(
    kernel_path: &PathBuf,
    initramfs_path: &PathBuf,
    output_path: &PathBuf,
) -> io::Result<()> {
    let workdir = std::env::temp_dir().join(format!("ochre-iso-{}", std::process::id()));
    std::fs::create_dir_all(&workdir)?;

    // Create boot directory structure for grub-mkrescue
    let boot_dir = workdir.join("boot");
    let grub_dir = boot_dir.join("grub");
    std::fs::create_dir_all(&grub_dir)?;

    // Copy kernel and initramfs
    let kernel_dest = boot_dir.join("vmlinuz");
    let initramfs_dest = boot_dir.join("initramfs.cpio");
    std::fs::copy(kernel_path, &kernel_dest)?;
    std::fs::copy(initramfs_path, &initramfs_dest)?;

    // GRUB config - kernel has embedded cmdline
    let grub_cfg = r#"
set timeout=5
set default=0

terminal_output console
serial --unit=0 --speed=115200 --word=8 --parity=no --stop=1

menuentry "OchreOS (Rust-first Linux)" {
    linux /boot/vmlinuz
    initrd /boot/initramfs.cpio
}
"#
    .to_string();
    std::fs::write(grub_dir.join("grub.cfg"), grub_cfg)?;

    // Use grub-mkrescue to create the ISO (handles BIOS + UEFI automatically).
    run_command(
        "grub-mkrescue",
        &[
            "-o",
            output_path.to_str().unwrap_or_default(),
            workdir.to_str().unwrap_or_default(),
        ],
    )?;

    println!(
        "Created bootable ISO (BIOS + UEFI via grub-mkrescue): {} ({} bytes)",
        output_path.display(),
        std::fs::metadata(output_path)?.len()
    );
    println!(
        "Write to USB with: sudo dd if={} of=/dev/sdX bs=4M conv=fsync status=progress && sync",
        output_path.display()
    );
    Ok(())
}

fn package_usb(
    kernel_path: &PathBuf,
    initramfs_path: &PathBuf,
    output_path: &PathBuf,
) -> io::Result<()> {
    const IMAGE_BYTES: u64 = 256 * 1024 * 1024;
    const PARTITION_START_SECTOR: u64 = 2048;
    const PARTITION_BYTES: u64 = IMAGE_BYTES - PARTITION_START_SECTOR * 512;
    const ESP_LABEL: &str = "OCHREOS";

    let workdir = env::temp_dir().join(format!("ochre-usb-{}", std::process::id()));
    let _ = fs::remove_dir_all(&workdir);
    let boot_dir = workdir.join("boot");
    let grub_dir = boot_dir.join("grub");
    let efi_dir = workdir.join("EFI").join("BOOT");
    fs::create_dir_all(&grub_dir)?;
    fs::create_dir_all(&efi_dir)?;

    let kernel_dest = boot_dir.join("vmlinuz");
    let initramfs_dest = boot_dir.join("initramfs.cpio");
    fs::copy(kernel_path, &kernel_dest)?;
    fs::copy(initramfs_path, &initramfs_dest)?;

    let grub_cfg = r#"
set timeout=5
set default=0

terminal_output console
serial --unit=0 --speed=115200 --word=8 --parity=no --stop=1

menuentry "OchreOS (Rust-first Linux)" {
    linux /boot/vmlinuz console=ttyS0,115200 rdinit=/init panic=1
    initrd /boot/initramfs.cpio
}
"#;
    fs::write(grub_dir.join("grub.cfg"), grub_cfg)?;

    // The removable-media loader embeds a tiny early configuration that finds
    // the ESP by filesystem label (OCHREOS), so it works regardless of whether
    // the firmware enumerates the USB as hd0, hd1, etc.
    let early_cfg = workdir.join("early.cfg");
    fs::write(
        &early_cfg,
        r#"insmod part_gpt
insmod fat
search --no-floppy --label OCHREOS --set=root
linux ($root)/boot/vmlinuz console=ttyS0,115200 rdinit=/init panic=1
initrd ($root)/boot/initramfs.cpio
boot
"#,
    )?;
    let efi_image = efi_dir.join("BOOTX64.EFI");
    run_command(
        "grub-mkstandalone",
        &[
            "-O",
            "x86_64-efi",
            "-o",
            efi_image.to_str().unwrap_or_default(),
            "--install-modules=part_gpt fat linux normal search search_label",
            "--compress=xz",
            &format!(
                "boot/grub/grub.cfg={}",
                early_cfg.to_str().unwrap_or_default()
            ),
        ],
    )?;

    let esp_image = workdir.join("esp.img");
    let file = File::create(&esp_image)?;
    file.set_len(PARTITION_BYTES)?;
    drop(file);
    run_command(
        "mkfs.vfat",
        &[
            "-F",
            "32",
            "-n",
            ESP_LABEL,
            "-i",
            "4F434852",
            esp_image.to_str().unwrap_or_default(),
        ],
    )?;
    for directory in ["::/EFI", "::/EFI/BOOT", "::/boot", "::/boot/grub"] {
        run_command(
            "mmd",
            &["-i", esp_image.to_str().unwrap_or_default(), directory],
        )?;
    }
    for (source, destination) in [
        (efi_image.as_path(), "::/EFI/BOOT/BOOTX64.EFI"),
        (kernel_dest.as_path(), "::/boot/vmlinuz"),
        (initramfs_dest.as_path(), "::/boot/initramfs.cpio"),
        (grub_dir.join("grub.cfg").as_path(), "::/boot/grub/grub.cfg"),
    ] {
        run_command(
            "mcopy",
            &[
                "-i",
                esp_image.to_str().unwrap_or_default(),
                source.to_str().unwrap_or_default(),
                destination,
            ],
        )?;
    }

    if let Some(parent) = output_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let image = File::create(output_path)?;
    image.set_len(IMAGE_BYTES)?;
    drop(image);
    run_command(
        "parted",
        &[
            "-s",
            output_path.to_str().unwrap_or_default(),
            "mklabel",
            "gpt",
        ],
    )?;
    run_command(
        "parted",
        &[
            "-s",
            "-a",
            "optimal",
            output_path.to_str().unwrap_or_default(),
            "mkpart",
            "ESP",
            "fat32",
            "1MiB",
            "100%",
        ],
    )?;
    run_command(
        "parted",
        &[
            "-s",
            output_path.to_str().unwrap_or_default(),
            "set",
            "1",
            "esp",
            "on",
        ],
    )?;

    let mut source = File::open(&esp_image)?;
    let mut destination = fs::OpenOptions::new().write(true).open(output_path)?;
    destination.seek(io::SeekFrom::Start(PARTITION_START_SECTOR * 512))?;
    io::copy(&mut source, &mut destination)?;
    destination.sync_all()?;

    println!(
        "Created bootable UEFI USB image (GPT + FAT32 ESP): {} ({} bytes)",
        output_path.display(),
        fs::metadata(output_path)?.len()
    );
    println!(
        "Write to a raw USB device with: sudo dd if={} of=/dev/sdX bs=4M conv=fsync status=progress && sync",
        output_path.display()
    );
    Ok(())
}

fn run_command(program: &str, args: &[&str]) -> io::Result<()> {
    let status = Command::new(program).args(args).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "`{program}` exited with {status}"
        )))
    }
}

fn print_help() {
    println!(
        "ochre-image — Rust image packager for OchreOS\n\n\
         USAGE:\n\
         cargo run -p ochre-image -- initramfs --init <binary> --service <binary> --uname <binary> --cat <binary> --display-runtime <binary> --output <archive>\n\
         cargo run -p ochre-image -- iso --kernel <bzImage> --initramfs <cpio> --output <iso>\n\
         cargo run -p ochre-image -- usb --kernel <bzImage> --initramfs <cpio> --output <image>\n\n\
         COMMANDS:\n\
         initramfs   Package PID 1, probe, utilities, display runtime, and console into newc cpio\n\
         iso         Create a BIOS + UEFI bootable ISO with GRUB\n\
         usb         Create a GPT + FAT32 UEFI bootable raw USB image\n\
         help        Show this help"
    );
}
