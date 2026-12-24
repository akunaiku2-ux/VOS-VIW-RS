# ADR-0005 — Android/desktop TLS dan webpki-roots

- Status: Accepted
- Date: 2026-12-24

## Context
CORE-HC-05 melarang `openssl-sys`; TLS harus berbasis Rust untuk desktop Windows dan Android arm64. OpenAlex adalah satu-satunya host eksternal.

## Decision
HTTP client memakai `ureq 3.5` dengan feature default `rustls` (provider `ring`, roots `webpki-roots`). Tidak mengaktifkan `native-tls` maupun provider `aws-lc-rs` (yang pada ureq 3.6 menggantikan ring) untuk menjaga build Windows/Android tetap sederhana dan deterministik secara toolchain. Host allowlist tetap tunggal; validasi URL/redirect di wrapper `bibsna-ingest`.

## Alternatives considered
- Native TLS/OS (ditolak: openssl-sys dilarang; perilaku per-platform berubah).
- aws-lc-rs (ditolak v1: kebutuhan cmake/perl pada runner multi-platform).

## Consequences
Roots Mozilla (webpki-roots) dipakai di semua platform termasuk Android — konsisten, tetapi pembaruan root mengikuti versi crate (terkunci Cargo.lock).

## Risks / Validation
Validasi: CI Windows check + Android build membuktikan provider ter-link; `cargo-deny` memastikan tidak ada openssl-sys transitif.
