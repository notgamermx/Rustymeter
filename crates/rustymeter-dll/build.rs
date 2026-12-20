fn main() {
    cc::Build::new()
        .file("src/varargs.c")
        .compile("rustymeter_varargs");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let def_path = std::path::Path::new(&manifest_dir).join("Exports.def");
    println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
    println!("cargo:rerun-if-changed=src/varargs.c");
    println!("cargo:rerun-if-changed=Exports.def");
}
