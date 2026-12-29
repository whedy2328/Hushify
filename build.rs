use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/hushify.rc");
    println!("cargo:rerun-if-changed=hushify.ico");
    println!("cargo:rerun-if-changed=assets/hushify.manifest");
    println!("cargo:rerun-if-env-changed=HUSHIFY_WINDRES");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    if let Some(windres) = env::var_os("HUSHIFY_WINDRES") {
        let obj = out.join("hushify-icon.o");
        if Command::new(windres)
            .args(["assets/hushify.rc", "-O", "coff", "-o"])
            .arg(&obj)
            .status()
            .is_ok_and(|s| s.success())
        {
            println!("cargo:rustc-link-arg={}", obj.display());
            return;
        }
    } else if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let res = out.join("hushify.res");
        let arg = format!("/fo{}", res.display());
        if Command::new("rc.exe")
            .args(["/nologo", &arg, "assets/hushify.rc"])
            .status()
            .is_ok_and(|s| s.success())
        {
            println!("cargo:rustc-link-arg={}", res.display());
            return;
        }
    }
    println!("cargo:warning=Executable icon resource compiler unavailable; bundled .ico will still be used by the tray.");
}
