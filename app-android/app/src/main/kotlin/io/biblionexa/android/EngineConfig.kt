package io.biblionexa.android

import uniffi.bibsna_ffi.FfiEngine

/**
 * Konfigurasi engine sesi. Jumlah thread dikunci ke [DEFAULT_THREADS]: FFI
 * menyimpan `rayon_threads` tetapi belum menerapkannya (lihat handoff
 * `ui-to-core`), jadi kontrol thread sengaja tidak ditampilkan di Settings.
 */
internal object EngineConfig {
    const val DEFAULT_THREADS = 4

    fun engine(): FfiEngine = FfiEngine(DEFAULT_THREADS.toUInt())
}
