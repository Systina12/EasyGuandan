use std::{env, path::PathBuf, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=licenses/NOTICES.txt");
    println!("cargo:rerun-if-changed=windows.rc");
    println!("cargo:rerun-if-changed=windows.manifest");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-env-changed=WINDRES_CPP");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let (file, result) = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let file = out.join("windows.res");
        let result = Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&file)
            .arg("windows.rc")
            .status();
        (file, result)
    } else {
        let file = out.join("windows.o");
        let mut rc = Command::new(env::var_os("WINDRES").unwrap_or_else(|| {
            if cfg!(windows) {
                "windres".into()
            } else {
                "x86_64-w64-mingw32-windres".into()
            }
        }));
        if let Ok(cpp) = env::var("WINDRES_CPP") {
            rc.arg(format!("--preprocessor={cpp}"));
        }
        let result = rc
            .args(["-i", "windows.rc", "-O", "coff", "-o"])
            .arg(&file)
            .status();
        (file, result)
    };
    assert!(
        result
            .expect("Install MinGW windres or the Windows SDK rc.exe")
            .success(),
        "Windows resources"
    );
    println!("cargo:rustc-link-arg={}", file.display());
}
