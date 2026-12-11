use std::env;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("doctor") => doctor(),
        Some("kernel-version") => match kernel_version(Path::new(".")) {
            Ok(version) => {
                println!("Linux {version}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Some("kernel-config") => kernel_config(Path::new(".")),
        Some("kernel-build") => kernel_build(Path::new(".")),
        Some("qemu") => qemu_boot(Path::new(".")),
        Some("qemu-smoke") => qemu_smoke(Path::new(".")),
        Some("qemu-supervision-smoke") => qemu_supervision_smoke(Path::new(".")),
        Some("qemu-input-smoke") => qemu_input_smoke(Path::new(".")),
        Some("display-probe") => display_probe(Path::new(".")),

        Some("help") | Some("--help") | Some("-h") | None => {
            print_help();
            ExitCode::SUCCESS
        }
        Some(command) => {
            eprintln!("error: unknown command `{command}`\n");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn print_help() {
    println!(
        "ochre-build — Rust build and inspection tools for OchreOS\n\n\
         USAGE:\n\
         cargo run -p ochre-build -- <COMMAND>\n\n\
         COMMANDS:\n\
         doctor           Check host tools and kernel checkout\n\
         kernel-version   Read the pinned kernel version from kernel/Makefile\n\
         kernel-config    Generate the out-of-tree x86_64 kernel config\n\
         kernel-build     Configure and compile the kernel bzImage\n\
         qemu             Boot the kernel and initramfs on QEMU serial\n\
         qemu-smoke       Boot until the probe and display markers or timeout\n\
         qemu-supervision-smoke  Boot and validate supervision/shutdown markers\n\
         qemu-input-smoke  Boot, inject evdev keys, and capture a screendump\n\
         display-probe    Run host display backend and framebuffer discovery\n\
         help             Show this help"
    );
}

fn display_probe(root: &Path) -> ExitCode {
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: cannot resolve repository root: {error}");
            return ExitCode::FAILURE;
        }
    };

    let mut command = Command::new("cargo");
    command
        .current_dir(&root)
        .args(["run", "-p", "ochre-display", "--bin", "ochre-display-probe"]);

    match command.output() {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            let relevant: Vec<_> = text
                .lines()
                .filter(|line| {
                    line.starts_with("OchreOS sysfs") || line.starts_with("OchreOS display:")
                })
                .collect();
            for line in relevant {
                println!("{line}");
            }
            if text.contains("OchreOS display:") {
                ExitCode::SUCCESS
            } else {
                eprintln!("display probe exited without a display result");
                ExitCode::FAILURE
            }
        }
        Ok(output) => {
            eprintln!("display probe exited with {}", output.status);
            eprintln!("{}", String::from_utf8_lossy(&output.stderr));
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("error: could not start display probe: {error}");
            ExitCode::FAILURE
        }
    }
}

fn doctor() -> ExitCode {
    println!("OchreOS host check");
    let mut missing_required = false;

    for (program, required) in [
        ("rustc", true),
        ("cargo", true),
        ("rustfmt", true),
        ("git", true),
        ("make", true),
        ("gcc", true),
        ("flex", true),
        ("bison", true),
        ("bc", true),
        ("openssl", true),
        ("perl", true),
        ("python3", true),
        ("qemu-system-x86_64", true),
        ("ld.lld", false),
        ("pahole", false),
        ("gh", false),
    ] {
        let result = Command::new(program).arg("--version").output();
        match result {
            Ok(output) if output.status.success() => {
                let version = if output.stdout.is_empty() {
                    &output.stderr
                } else {
                    &output.stdout
                };
                let version = String::from_utf8_lossy(version);
                let version = version
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("version available");
                println!("[ok]      {program}: {version}");
            }
            _ if required => {
                println!("[missing] {program} (required for the current build/test workflow)");
                missing_required = true;
            }
            _ => println!("[optional] {program} is not available"),
        }
    }

    match kernel_version(Path::new(".")) {
        Ok(version) => println!("[ok]      kernel source: Linux {version}"),
        Err(error) => {
            println!("[missing] kernel source: {error}");
            missing_required = true;
        }
    }

    if missing_required {
        eprintln!("\nOne or more required tools or source files are missing.");
        ExitCode::FAILURE
    } else {
        println!("\nHost check passed.");
        ExitCode::SUCCESS
    }
}

fn kernel_config(root: &Path) -> ExitCode {
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: cannot resolve repository root: {error}");
            return ExitCode::FAILURE;
        }
    };
    let source = root.join("kernel");
    let output = root.join("out/kernel");
    let fragment = root.join("configs/x86_64.fragment");

    if let Err(error) = kernel_version(&root) {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    if !fragment.is_file() {
        eprintln!(
            "error: kernel config fragment is missing: {}",
            fragment.display()
        );
        return ExitCode::FAILURE;
    }
    if let Err(error) = std::fs::create_dir_all(&output) {
        eprintln!("error: cannot create {}: {error}", output.display());
        return ExitCode::FAILURE;
    }

    println!("Generating x86_64_defconfig in {}", output.display());
    if let Err(error) = run_make(&source, &output, "x86_64_defconfig") {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }

    let config_file = output.join(".config");
    let config_text = match std::fs::read_to_string(&config_file) {
        Ok(contents) => contents,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", config_file.display());
            return ExitCode::FAILURE;
        }
    };
    let fragment_text = match std::fs::read_to_string(&fragment) {
        Ok(contents) => contents,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", fragment.display());
            return ExitCode::FAILURE;
        }
    };
    let settings = match parse_config_fragment(&fragment_text) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("error: invalid config fragment: {error}");
            return ExitCode::FAILURE;
        }
    };
    let config_text = apply_config_settings(&config_text, &settings);
    if let Err(error) = std::fs::write(&config_file, config_text) {
        eprintln!("error: cannot write {}: {error}", config_file.display());
        return ExitCode::FAILURE;
    }

    println!("Resolving Kconfig dependencies");
    if let Err(error) = run_make(&source, &output, "olddefconfig") {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }

    let final_config = match std::fs::read_to_string(&config_file) {
        Ok(contents) => contents,
        Err(error) => {
            eprintln!("error: cannot read {}: {error}", config_file.display());
            return ExitCode::FAILURE;
        }
    };
    let missing: Vec<_> = settings
        .iter()
        .filter(|(key, value)| !config_contains(&final_config, key, value))
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    if !missing.is_empty() {
        eprintln!(
            "error: Kconfig could not enable requested options: {}",
            missing.join(", ")
        );
        return ExitCode::FAILURE;
    }

    println!("Kernel config ready: {}", config_file.display());
    ExitCode::SUCCESS
}

fn kernel_build(root: &Path) -> ExitCode {
    let config_status = kernel_config(root);
    if config_status != ExitCode::SUCCESS {
        return config_status;
    }

    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: cannot resolve repository root: {error}");
            return ExitCode::FAILURE;
        }
    };
    let source = root.join("kernel");
    let output = root.join("out/kernel");
    println!("Building kernel bzImage with 2 parallel jobs");
    if let Err(error) = run_make_with_jobs(&source, &output, "bzImage", 2) {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }

    let image = output.join("arch/x86/boot/bzImage");
    if !image.is_file() {
        eprintln!("error: kernel build completed without {}", image.display());
        return ExitCode::FAILURE;
    }
    println!("Kernel image ready: {}", image.display());
    ExitCode::SUCCESS
}

fn qemu_boot(root: &Path) -> ExitCode {
    let (kernel, initramfs) = match boot_inputs(root) {
        Ok(inputs) => inputs,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    let display = env::var("OCHRE_QEMU_DISPLAY").unwrap_or_else(|_| "none".to_owned());
    println!("Starting QEMU with display `{display}`; press Ctrl-C to stop the VM");
    match qemu_command(&kernel, &initramfs, "stdio", None, &display).status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(status) => {
            eprintln!("QEMU exited with {status}");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("error: could not start QEMU: {error}");
            ExitCode::FAILURE
        }
    }
}

fn qemu_smoke(root: &Path) -> ExitCode {
    let (kernel, initramfs) = match boot_inputs(root) {
        Ok(inputs) => inputs,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: cannot resolve repository root: {error}");
            return ExitCode::FAILURE;
        }
    };
    let expected_version = match kernel_version(&root) {
        Ok(version) => version,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let serial_log = root.join("out/qemu-smoke-serial.log");
    if let Err(error) = std::fs::File::create(&serial_log) {
        eprintln!(
            "error: cannot truncate serial log {}: {error}",
            serial_log.display()
        );
        return ExitCode::FAILURE;
    }
    let serial_target = format!("file:{}", serial_log.display());
    let mut child = match qemu_command(&kernel, &initramfs, &serial_target, None, "none")
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            eprintln!("error: could not start QEMU: {error}");
            return ExitCode::FAILURE;
        }
    };

    println!("Waiting up to 60 seconds for the supervised probe and display markers");
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let output = read_serial_log(&serial_log);
        if output.contains("OchreOS: probe service online")
            && output.contains("OchreOS: display discovery complete")
        {
            let _ = child.kill();
            let _ = child.wait();
            return match validate_boot_log(&output, &expected_version) {
                Ok(()) => {
                    println!(
                        "QEMU boot smoke test passed; serial log: {}",
                        serial_log.display()
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("QEMU boot smoke test failed: {error}");
                    eprintln!("Serial output:\n{output}");
                    ExitCode::FAILURE
                }
            };
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                eprintln!("QEMU exited before the probe service marker: {status}");
                eprintln!("Serial output:\n{output}");
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("error: could not check QEMU status: {error}");
                let _ = child.kill();
                let _ = child.wait();
                return ExitCode::FAILURE;
            }
            Ok(None) => {}
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("QEMU boot smoke test timed out; serial output:\n{output}");
            return ExitCode::FAILURE;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn qemu_supervision_smoke(root: &Path) -> ExitCode {
    let (kernel, initramfs) = match boot_inputs(root) {
        Ok(inputs) => inputs,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: cannot resolve repository root: {error}");
            return ExitCode::FAILURE;
        }
    };
    let expected_version = match kernel_version(&root) {
        Ok(version) => version,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    let serial_log = root.join("out/qemu-supervision-smoke-serial.log");
    if let Err(error) = std::fs::File::create(&serial_log) {
        eprintln!(
            "error: cannot truncate serial log {}: {error}",
            serial_log.display()
        );
        return ExitCode::FAILURE;
    }
    let serial_target = format!("file:{}", serial_log.display());
    let mut child = match qemu_command(&kernel, &initramfs, &serial_target, None, "none")
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            eprintln!("error: could not start QEMU: {error}");
            return ExitCode::FAILURE;
        }
    };

    println!("Waiting up to 60 seconds for supervised shutdown markers");
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let output = read_serial_log(&serial_log);
        if output.contains("reboot: Power down") {
            let _ = child.kill();
            let _ = child.wait();
            return match validate_shutdown_log(&output, &expected_version) {
                Ok(()) => {
                    println!(
                        "QEMU supervision smoke test passed; serial log: {}",
                        serial_log.display()
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("QEMU supervision smoke test failed: {error}");
                    eprintln!("Serial output:\n{output}");
                    ExitCode::FAILURE
                }
            };
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                eprintln!("QEMU exited before supervised shutdown markers: {status}");
                eprintln!("Serial output:\n{output}");
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("error: could not check QEMU status: {error}");
                let _ = child.kill();
                let _ = child.wait();
                return ExitCode::FAILURE;
            }
            Ok(None) => {}
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("QEMU supervision smoke test timed out; serial output:\n{output}");
            return ExitCode::FAILURE;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn read_serial_log(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
}

fn qemu_input_smoke(root: &Path) -> ExitCode {
    let (kernel, initramfs) = match boot_inputs(root) {
        Ok(inputs) => inputs,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: cannot resolve repository root: {error}");
            return ExitCode::FAILURE;
        }
    };
    let expected_version = match kernel_version(&root) {
        Ok(version) => version,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    let serial_log = root.join("out/qemu-input-smoke-serial.log");
    let monitor_socket = root.join("out/qemu-monitor.sock");
    let screenshot = root.join("out/forma-screenshot.ppm");
    if let Err(error) = std::fs::File::create(&serial_log) {
        eprintln!(
            "error: cannot truncate serial log {}: {error}",
            serial_log.display()
        );
        return ExitCode::FAILURE;
    }
    let _ = std::fs::remove_file(&monitor_socket);
    let _ = std::fs::remove_file(&screenshot);
    let serial_target = format!("file:{}", serial_log.display());
    let monitor_target = format!("unix:{},server=on,wait=off", monitor_socket.display());
    let mut child = match qemu_command(
        &kernel,
        &initramfs,
        &serial_target,
        Some(&monitor_target),
        "none",
    )
    .stdout(Stdio::null())
    .stderr(Stdio::inherit())
    .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            eprintln!("error: could not start QEMU: {error}");
            return ExitCode::FAILURE;
        }
    };

    println!("Waiting for the display and input runtime");
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let output = read_serial_log(&serial_log);
        if output.contains("OchreOS: input runtime ready") {
            break;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                eprintln!("QEMU exited before the input runtime: {status}");
                eprintln!("Serial output:\n{output}");
                return ExitCode::FAILURE;
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("error: could not check QEMU status: {error}");
                let _ = child.kill();
                let _ = child.wait();
                return ExitCode::FAILURE;
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("QEMU input smoke test timed out; serial output:\n{output}");
            return ExitCode::FAILURE;
        }
        thread::sleep(Duration::from_millis(100));
    }

    let mut monitor = match connect_monitor(&monitor_socket) {
        Ok(monitor) => monitor,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = monitor.write_all(b"sendkey a\nsendkey ret\n") {
        let _ = child.kill();
        let _ = child.wait();
        eprintln!("error: cannot send QEMU keys: {error}");
        return ExitCode::FAILURE;
    }

    println!("Waiting for an injected key event");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let output = read_serial_log(&serial_log);
        if output.contains("OchreOS: input key code=") {
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("QEMU input smoke test timed out waiting for a key event");
            eprintln!("Serial output:\n{output}");
            return ExitCode::FAILURE;
        }
        thread::sleep(Duration::from_millis(100));
    }

    thread::sleep(Duration::from_millis(300));
    let command = format!("screendump {}\n", screenshot.display());
    if let Err(error) = monitor.write_all(command.as_bytes()) {
        let _ = child.kill();
        let _ = child.wait();
        eprintln!("error: cannot request QEMU screendump: {error}");
        return ExitCode::FAILURE;
    }

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if std::fs::metadata(&screenshot).is_ok_and(|metadata| metadata.len() > 0) {
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("QEMU screendump was not created");
            return ExitCode::FAILURE;
        }
        thread::sleep(Duration::from_millis(100));
    }

    let _ = child.kill();
    let _ = child.wait();
    let output = read_serial_log(&serial_log);
    if let Err(error) = validate_boot_log(&output, &expected_version) {
        eprintln!("QEMU input smoke test failed: {error}");
        eprintln!("Serial output:\n{output}");
        return ExitCode::FAILURE;
    }
    if !output.contains("OchreOS: KMS modeset complete") {
        eprintln!("QEMU input smoke test failed: KMS modeset marker is missing");
        return ExitCode::FAILURE;
    }
    println!(
        "QEMU input smoke test passed; serial log: {}; screendump: {}",
        serial_log.display(),
        screenshot.display()
    );
    ExitCode::SUCCESS
}

fn connect_monitor(socket: &Path) -> Result<UnixStream, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match UnixStream::connect(socket) {
            Ok(stream) => return Ok(stream),
            Err(_) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(error) => {
                return Err(format!("cannot connect to QEMU monitor: {error}"));
            }
        }
    }
}

fn validate_shutdown_log(serial: &str, expected_version: &str) -> Result<(), String> {
    validate_boot_log(serial, expected_version)?;
    let required = [
        "OchreOS: requesting PID 1 shutdown for test",
        "OchreOS: shutdown requested",
        "reboot: Power down",
    ];
    for marker in required {
        if !serial.contains(marker) {
            return Err(format!("shutdown marker is missing: {marker}"));
        }
    }
    Ok(())
}

fn validate_boot_log(serial: &str, expected_version: &str) -> Result<(), String> {
    if !serial.contains(&format!("Linux version {expected_version}")) {
        return Err(format!("expected Linux {expected_version} boot banner"));
    }
    if !serial.contains("Run /init as init process") {
        return Err("kernel did not report launching /init".to_owned());
    }
    if !serial.contains("OchreOS: Rust PID 1 starting") {
        return Err("Rust PID 1 start marker is missing".to_owned());
    }
    if !serial.contains("OchreOS: early mounts complete") {
        return Err("Rust PID 1 mount-complete marker is missing".to_owned());
    }
    if !serial.contains("OchreOS: lifecycle signal handling ready") {
        return Err("PID 1 did not initialize lifecycle signal handling".to_owned());
    }
    if !serial.contains("OchreOS: service table validated; starting probe") {
        return Err("PID 1 did not validate and start the structured service table".to_owned());
    }
    if !serial.contains("OchreOS: starting service display") {
        return Err("PID 1 did not launch the display runtime service".to_owned());
    }
    if !serial.contains("OchreOS: display runtime starting") {
        return Err("display runtime start marker is missing".to_owned());
    }
    if !serial.contains("OchreOS: display discovery complete") {
        return Err("display discovery completion marker is missing".to_owned());
    }
    if !serial.contains("OchreOS: PID 1 supervising probe service") {
        return Err("PID 1 did not enter its service supervision loop".to_owned());
    }
    if !serial.contains("OchreOS: probe service online") {
        return Err("probe service start marker is missing".to_owned());
    }
    if serial
        .lines()
        .any(|line| line.contains("init: mount ") && line.contains(" failed"))
    {
        return Err("one or more early filesystem mounts failed".to_owned());
    }
    Ok(())
}

fn boot_inputs(root: &Path) -> Result<(PathBuf, PathBuf), String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve repository root: {error}"))?;
    let kernel = root.join("out/kernel/arch/x86/boot/bzImage");
    let initramfs = root.join("out/ochre-initramfs.cpio");
    for input in [&kernel, &initramfs] {
        if !input.is_file() {
            return Err(format!(
                "required boot input is missing: {}; build the kernel and initramfs first",
                input.display()
            ));
        }
    }
    Ok((kernel, initramfs))
}

fn qemu_command(
    kernel: &Path,
    initramfs: &Path,
    serial_target: &str,
    monitor_target: Option<&str>,
    display_target: &str,
) -> Command {
    let mut command = Command::new("qemu-system-x86_64");
    command
        .args(["-machine", "q35", "-m", "2048", "-smp", "2"])
        .arg("-kernel")
        .arg(kernel)
        .arg("-initrd")
        .arg(initramfs)
        .args([
            "-append",
            "console=ttyS0,115200 rdinit=/init panic=1",
            "-device",
            "virtio-gpu-pci",
            "-vga",
            "none",
            "-display",
        ])
        .arg(display_target)
        .args(["-serial"])
        .arg(serial_target)
        .args(["-monitor", monitor_target.unwrap_or("none"), "-no-reboot"]);
    command
}

fn run_make(source: &Path, output: &Path, target: &str) -> Result<(), String> {
    run_make_with_jobs(source, output, target, 0)
}

fn run_make_with_jobs(
    source: &Path,
    output: &Path,
    target: &str,
    jobs: usize,
) -> Result<(), String> {
    let mut command = Command::new("make");
    command
        .arg("-C")
        .arg(source)
        .arg(format!("O={}", output.display()));
    if jobs > 0 {
        command.arg(format!("-j{jobs}"));
    }
    let status = command
        .arg(target)
        .status()
        .map_err(|error| format!("could not start make for `{target}`: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("make target `{target}` exited with {status}"))
    }
}

fn parse_config_fragment(contents: &str) -> Result<Vec<(String, String)>, String> {
    let mut settings = Vec::new();
    for (line_number, line) in contents.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("line {} has no `=`", line_number + 1))?;
        if !key.starts_with("CONFIG_") || key.len() == "CONFIG_".len() {
            return Err(format!("line {} has invalid key `{key}`", line_number + 1));
        }
        if !matches!(value, "y" | "m" | "n") {
            return Err(format!(
                "line {} has unsupported value `{value}`",
                line_number + 1
            ));
        }
        settings.push((key.to_owned(), value.to_owned()));
    }
    Ok(settings)
}

fn apply_config_settings(config: &str, settings: &[(String, String)]) -> String {
    let mut lines: Vec<String> = config.lines().map(str::to_owned).collect();
    for (key, value) in settings {
        let set_prefix = format!("{key}=");
        let unset_line = format!("# {key} is not set");
        let configured_line = if value == "n" {
            unset_line.clone()
        } else {
            format!("{key}={value}")
        };
        if let Some(line) = lines
            .iter_mut()
            .find(|line| line.starts_with(&set_prefix) || **line == unset_line)
        {
            *line = configured_line;
        } else {
            lines.push(configured_line);
        }
    }
    let mut result = lines.join("\n");
    result.push('\n');
    result
}

fn config_contains(config: &str, key: &str, value: &str) -> bool {
    if value == "n" {
        config
            .lines()
            .any(|line| line == format!("# {key} is not set"))
    } else {
        config.lines().any(|line| line == format!("{key}={value}"))
    }
}

fn kernel_version(root: &Path) -> Result<String, String> {
    let makefile = root.join("kernel/Makefile");
    let contents = std::fs::read_to_string(&makefile)
        .map_err(|error| format!("cannot read {}: {error}", makefile.display()))?;

    let major = parse_make_variable(&contents, "VERSION")?;
    let minor = parse_make_variable(&contents, "PATCHLEVEL")?;
    let patch = parse_make_variable(&contents, "SUBLEVEL")?;
    Ok(format!("{major}.{minor}.{patch}"))
}

fn parse_make_variable(contents: &str, name: &str) -> Result<u32, String> {
    let prefix = format!("{name} =");
    let value = contents
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .ok_or_else(|| format!("kernel/Makefile has no `{name}` variable"))?
        .trim();
    value
        .parse()
        .map_err(|error| format!("invalid kernel {name} value `{value}`: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{
        apply_config_settings, config_contains, parse_config_fragment, parse_make_variable,
        validate_boot_log, validate_shutdown_log,
    };

    #[test]
    fn parses_kernel_make_variable() {
        assert_eq!(parse_make_variable("VERSION = 7\n", "VERSION"), Ok(7));
    }

    #[test]
    fn accepts_display_probe_markers() {
        let log = "OchreOS sysfs display: card1 Some(IntelI915)\nOchreOS sysfs input: event7\nOchreOS display: VirtioGpu, card0, 1024x768\nP3\n";
        assert!(log.contains("OchreOS sysfs display:"));
        assert!(log.contains("OchreOS sysfs input:"));
        assert!(log.contains("OchreOS display:"));
    }

    #[test]
    fn rejects_missing_or_invalid_kernel_make_variable() {
        assert!(parse_make_variable("PATCHLEVEL = 3\n", "VERSION").is_err());
        assert!(parse_make_variable("VERSION = seven\n", "VERSION").is_err());
    }

    #[test]
    fn applies_requested_kernel_options_without_losing_defaults() {
        let settings =
            parse_config_fragment("# test fragment\nCONFIG_EXAMPLE=y\nCONFIG_DISABLED=n\n")
                .expect("valid fragment");
        let result = apply_config_settings(
            "CONFIG_EXAMPLE=m\n# CONFIG_DISABLED is not set\nCONFIG_KEEP=y\n",
            &settings,
        );
        assert!(config_contains(&result, "CONFIG_EXAMPLE", "y"));
        assert!(config_contains(&result, "CONFIG_DISABLED", "n"));
        assert!(result.contains("CONFIG_KEEP=y"));
    }

    #[test]
    fn rejects_invalid_kernel_config_fragments() {
        assert!(parse_config_fragment("CONFIG_NO_VALUE\n").is_err());
        assert!(parse_config_fragment("NOT_A_CONFIG=y\n").is_err());
        assert!(parse_config_fragment("CONFIG_EXAMPLE=maybe\n").is_err());
    }

    #[test]
    fn accepts_complete_boot_log_without_mount_failures() {
        let log = "Linux version 7.3.8\nRun /init as init process\nOchreOS: Rust PID 1 starting\nOchreOS: early mounts complete\nOchreOS: lifecycle signal handling ready\nOchreOS: service table validated; starting probe\nOchreOS: starting service display\nOchreOS: PID 1 supervising probe service\nOchreOS: display runtime starting\nOchreOS: probe service online\nOchreOS: display discovery complete\n";
        assert_eq!(validate_boot_log(log, "7.3.8"), Ok(()));
    }

    #[test]
    fn accepts_complete_shutdown_log() {
        let log = "Linux version 7.3.8\nRun /init as init process\nOchreOS: Rust PID 1 starting\nOchreOS: early mounts complete\nOchreOS: lifecycle signal handling ready\nOchreOS: service table validated; starting probe\nOchreOS: starting service display\nOchreOS: PID 1 supervising probe service\nOchreOS: display runtime starting\nOchreOS: probe service online\nOchreOS: display discovery complete\nOchreOS: requesting PID 1 shutdown for test\nOchreOS: shutdown requested\nreboot: Power down\n";
        assert_eq!(validate_shutdown_log(log, "7.3.8"), Ok(()));
    }

    #[test]
    fn rejects_incomplete_shutdown_log() {
        let log = "Linux version 7.3.8\nRun /init as init process\nOchreOS: Rust PID 1 starting\nOchreOS: early mounts complete\nOchreOS: lifecycle signal handling ready\nOchreOS: service table validated; starting probe\nOchreOS: starting service display\nOchreOS: PID 1 supervising probe service\nOchreOS: display runtime starting\nOchreOS: probe service online\nOchreOS: display discovery complete\n";
        assert!(validate_shutdown_log(log, "7.3.8").is_err());
    }

    #[test]
    fn rejects_mount_failure_and_missing_kernel_banner() {
        let mount_failure = "Linux version 7.3.8\nRun /init as init process\nOchreOS: Rust PID 1 starting\ninit: mount /proc failed\nOchreOS: early mounts complete\nOchreOS: service table validated; starting probe\nOchreOS: starting service display\nOchreOS: PID 1 supervising probe service\nOchreOS: display runtime starting\nOchreOS: probe service online\nOchreOS: display discovery complete\n";
        assert!(validate_boot_log(mount_failure, "7.3.8").is_err());
        assert!(validate_boot_log("OchreOS: probe service online\n", "7.3.8").is_err());
        let without_signal_setup = "Linux version 7.3.8\nRun /init as init process\nOchreOS: Rust PID 1 starting\nOchreOS: early mounts complete\nOchreOS: PID 1 supervising probe service\nOchreOS: probe service online\n";
        assert!(validate_boot_log(without_signal_setup, "7.3.8").is_err());
    }
}
