use std::{env, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/platforms");
    let mut cc = cc::Build::new();
    cc.include("src/platforms");
    match env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => {
            cc.file("src/platforms/macos/panel.m")
                .flag("-fobjc-arc")
                .flag("-fblocks")
                .compile("panel");
            for framework in ["AppKit", "QuartzCore", "Metal"] {
                println!("cargo:rustc-link-lib=framework={framework}");
            }
        }
        "linux" => {
            println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
            let gtk = Command::new("pkg-config")
                .args(["--cflags", "--libs", "gtk+-3.0"])
                .output()
                .expect("Install pkg-config and the GTK 3 development files");
            assert!(
                gtk.status.success(),
                "GTK 3 development files missing: {}",
                String::from_utf8_lossy(&gtk.stderr)
            );
            let flags = String::from_utf8(gtk.stdout).unwrap();
            let mut libs = vec![];
            for flag in flags.split_whitespace() {
                if let Some(lib) = flag.strip_prefix("-l") {
                    libs.push(lib);
                } else if let Some(path) = flag.strip_prefix("-L") {
                    println!("cargo:rustc-link-search=native={path}");
                } else {
                    cc.flag(flag);
                }
            }
            cc.file("src/platforms/linux/panel.c").compile("panel");
            for lib in libs {
                println!("cargo:rustc-link-lib={lib}");
            }
            println!("cargo:rustc-link-lib=dl");
        }
        "windows" => {
            cc.file("src/platforms/windows/panel.c").compile("panel");
            for lib in ["user32", "gdi32", "shell32"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        _ => panic!("Pocket Pals supports macOS, Linux and Windows"),
    }
}
