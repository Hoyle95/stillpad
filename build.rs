fn main() {
    println!("cargo:rerun-if-changed=assets/stillpad.rc");
    println!("cargo:rerun-if-changed=assets/stillpad.ico");
    embed_resource::compile("assets/stillpad.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
