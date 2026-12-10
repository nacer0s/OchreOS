fn main() {
    // This binary provides its own `_start` and only uses `core` plus raw Linux
    // syscalls. Do not link the host C runtime or startup objects into PID 1.
    println!("cargo:rustc-link-arg-bin=ochre-init=-nostdlib");
    println!("cargo:rustc-link-arg-bin=ochre-init=-static");
    println!("cargo:rustc-link-arg-bin=ochre-init=-no-pie");
    println!("cargo:rustc-link-arg-bin=ochre-init=-Wl,-e,_start");
}
