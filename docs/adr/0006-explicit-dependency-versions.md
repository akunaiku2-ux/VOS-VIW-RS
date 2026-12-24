# ADR-0006 — Explicit dependency versions dan multi-workspace strategy

- Status: Accepted
- Date: 2026-12-24
- Supersedes: (tidak ada)

## Context
Workspace AGENT-UI (`windows/Cargo.toml`) harus tetap dapat berdiri sendiri; inheritance `workspace = true` dari workspace core akan mengikatnya (master §3.3, CORE-HC-04).

## Decision
- `rust/Cargo.toml` virtual workspace hanya mendaftarkan anggota, edition, resolver.
- Setiap crate di `rust/crates/*` menulis versi dependensi secara eksplisit; pewarisan workspace dilarang dan ditegakkan CI.
- UI mengonsumsi core sebagai dependensi path/git sesuai kontrak publik, bukan melalui inheritance.

## Alternatives considered
- Root workspace gabungan (ditolak: melanggar kemandirian workspace UI).
- workspace.dependencies terpusat (ditolak untuk alasan sama).

## Consequences
Sedikit duplikasi string versi; sebagai gantinya workspace UI bebas dan versi tiap crate dapat dibaca mandiri. `Cargo.lock` tunggal workspace core dikomit & dipakai `--locked`.

## Risks / Validation
CI step memindai `workspace = true` di rust/crates dan menggagalkan bila ditemukan.
