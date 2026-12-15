//! FreeType and libjpeg-turbo's decoder for the browser: the archives tools/web_panel.py made
//! of their sources (LP_WEB_LIBS names their folder), linked into the program. Without them
//! the crate can still be checked (cargo check, cargo clippy: what CI does); only a build
//! needs them.
fn main() {
    println!("cargo:rerun-if-env-changed=LP_WEB_LIBS");
    match std::env::var("LP_WEB_LIBS") {
        Ok(folder) => {
            println!("cargo:rustc-link-search=native={folder}");
            println!("cargo:rustc-link-lib=static=freetype");
            println!("cargo:rustc-link-lib=static=jpeg");
        }
        Err(_) => println!(
            "cargo:warning=LP_WEB_LIBS is not set: the program will not link (tools/web_panel.py builds it)"
        ),
    }
}
