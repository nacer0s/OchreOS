fn main() {
    println!("cargo:rustc-link-arg-bin=uname=-nostdlib");
    println!("cargo:rustc-link-arg-bin=uname=-static");
    println!("cargo:rustc-link-arg-bin=uname=-no-pie");
    println!("cargo:rustc-link-arg-bin=uname=-Wl,-e,_start");
    println!("cargo:rustc-link-arg-bin=uname=-nodefaultlibs");

    println!("cargo:rustc-link-arg-bin=cat=-nostdlib");
    println!("cargo:rustc-link-arg-bin=cat=-static");
    println!("cargo:rustc-link-arg-bin=cat=-no-pie");
    println!("cargo:rustc-link-arg-bin=cat=-Wl,-e,_start");
    println!("cargo:rustc-link-arg-bin=cat=-nodefaultlibs");
}
