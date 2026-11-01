fn main() {
    windows_bindgen::builder()
        .input_default()
        .flat()
        .filter_file("bindings.txt")
        .output(std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("bindings.rs"))
        .write();
    println!("cargo:rerun-if-changed=bindings.txt");
    println!("cargo:rerun-if-changed=transform.hlsl");
}
