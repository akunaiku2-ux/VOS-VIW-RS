# AGENT-RESEARCH — Event, Galat, dan Pembatalan (v0.1.0)

**Status:** Draft kontrak v0.1.0. **Owner:** AGENT-RESEARCH.

## 1. Hierarki galat

| Tipe | Crate | Varian |
| --- | --- | --- |
| `ModelError` | `res-model` | `Cancelled`, `InvalidInput(String)` |
| `DbError` | `res-db` | `Sqlite(rusqlite::Error)`, `SqliteTooOld { found }` |
| `SvgError` | `res-svg` | `InvalidSize`, `InvalidColour(String)` |
| `CoreError` | `res-core` | `Db`, `Model`, `Svg` (transparent, sebab tidak hilang) |
| `FfiError` | `res-ffi` | `Panic`, `Internal(String)` |

Aturan:
- Tidak ada `unwrap()`/`expect()` pada jalur runtime atau input tak tepercaya.
- Pesan galat tidak memuat kunci API, token, atau isi berkas pengguna.

## 2. Pembatalan

- `CancellationToken` adalah `Arc<AtomicBool>`; `cancel()` idempoten.
- Komputasi berat wajib memanggil `checkpoint()` dan meneruskan `Err(Cancelled)` ke atas.

## 3. Progres

- Nilai progres selalu `f64` di `0.0..=1.0` (`clamp_progress`; NaN → 0.0).
- Frekuensi event (target M2+): dibatasi 150–250 ms.

## 4. Event

v0.1.0 **tidak** mengekspor event. Callback progres dan event bus dijadwalkan pada M2 bersama
kontrak `research-api-spec.md` revisi berikutnya.
