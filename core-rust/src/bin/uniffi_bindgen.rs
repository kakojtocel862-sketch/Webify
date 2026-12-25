//! Генератор биндингов UniFFI (`uniffi-bindgen`).
//!
//! Собирается только с фичей `cli`:
//! `cargo run -p webify-core --features cli --bin uniffi-bindgen -- generate --library <cdylib> --language kotlin --out-dir <dir>`

fn main() {
    uniffi::uniffi_bindgen_main()
}
