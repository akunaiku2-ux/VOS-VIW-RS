//! Build script: ikon aplikasi + VERSIONINFO Windows (master §5.1).
//!
//! Hanya aktif pada target Windows; pada target lain menjadi no-op
//! sehingga `cargo check`/`cargo test` di platform lain tetap jalan.

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set(
            "FileDescription",
            "Biblionexa — Bibliometrics & SNA Workstation",
        );
        res.set("ProductName", "Biblionexa");
        res.set("CompanyName", "Biblionexa");
        res.set("FileVersion", "1.0.0.0");
        res.set("ProductVersion", "1.0.0.0");
        res.set("LegalCopyright", "Apache-2.0");
        if let Err(e) = res.compile() {
            panic!("winresource compile failed: {e}");
        }
    }
}
