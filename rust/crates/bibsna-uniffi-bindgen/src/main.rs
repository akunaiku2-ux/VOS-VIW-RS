//! Local UniFFI binding generator binary (ADR-0012).
//!
//! Invoked by CI as:
//! `bibsna-uniffi-bindgen generate --library <libbibsna_ffi.so> --language kotlin --out-dir <dir>`

fn main() {
    uniffi::uniffi_bindgen_main()
}
