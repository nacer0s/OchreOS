fn main() {
    // The service owns its process entrypoint and uses only core and syscalls.
    println!("cargo:rustc-link-arg-bin=ochre-probe=-nostdlib");
    println!("cargo:rustc-link-arg-bin=ochre-probe=-static");
    println!("cargo:rustc-link-arg-bin=ochre-probe=-no-pie");
    println!("cargo:rustc-link-arg-bin=ochre-probe=-Wl,-e,_start");
}
