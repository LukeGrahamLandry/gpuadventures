use fs_extra::copy_items;
use fs_extra::dir::CopyOptions;
use std::env;

fn main() {
    println!("cargo:rerun-if-changed=assets/*");

    let out_dir = env::var("OUT_DIR").unwrap();
    let mut copy_options = CopyOptions::new();
    copy_options.overwrite = true;
    copy_items(&["assets/"], out_dir, &copy_options).unwrap();
}
