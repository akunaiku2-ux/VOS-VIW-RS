//! Local UniFFI binding generator for `libres_ffi.so` (see docs/contracts/research-uniffi-contract.md).
//!
//! Invoked by CI as:
//! `cargo run -p res-uniffi-bindgen -- generate --library <libres_ffi.so> --language kotlin --out-dir <dir>`

fn main() {
    uniffi::uniffi_bindgen_main()
}
