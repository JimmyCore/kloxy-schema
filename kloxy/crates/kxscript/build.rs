fn main() {
    println!("cargo:rerun-if-changed=src/isolate.cpp");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        cc::Build::new().cpp(true).file("src/isolate.cpp").compile("isolate");
        println!("cargo:rustc-link-lib=userenv");
        println!("cargo:rustc-link-lib=advapi32");
    }
}
