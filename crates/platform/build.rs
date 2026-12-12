fn main() {
    println!("cargo:rerun-if-changed=src/windows/recycle.cpp");
    println!("cargo:rerun-if-changed=src/windows/limits.cpp");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        cc::Build::new()
            .cpp(true)
            .file("src/windows/recycle.cpp")
            .file("src/windows/limits.cpp")
            .compile("omnipack_recycle");
        println!("cargo:rustc-link-lib=ole32");
        println!("cargo:rustc-link-lib=shell32");
        println!("cargo:rustc-link-lib=uuid");
    }
}
