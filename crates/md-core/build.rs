fn main() {
    println!("cargo:rerun-if-changed=../../proto/control.proto");
    let protoc = protoc_bin_vendored::protoc_bin_path().expect("bundled protoc is available");
    std::env::set_var("PROTOC", protoc);
    prost_build::Config::new()
        .compile_protos(&["../../proto/control.proto"], &["../../proto"])
        .expect("compile control.proto");
}
