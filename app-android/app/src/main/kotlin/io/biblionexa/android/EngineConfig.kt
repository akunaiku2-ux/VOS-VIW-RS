package io.biblionexa.android

import uniffi.bibsna_ffi.FfiEngine

/**
 * Konfigurasi engine sesi. Jumlah thread pekerja dipilih di Settings (A-05) dan
 * diterapkan FFI lewat pool khusus per engine ([FfiEngine] `rayon_threads`).
 * Dibatasi ke jumlah inti CPU perangkat dan [MAX_THREADS_CAP] agar aman di ponsel.
 */
internal object EngineConfig {
    const val DEFAULT_THREADS = 4
    private const val MAX_THREADS_CAP = 8

    @Volatile
    private var currentThreads: Int = minOf(DEFAULT_THREADS, maxThreads())

    /** Batas atas slider thread: jumlah inti, minimal 2, maksimal [MAX_THREADS_CAP]. */
    fun maxThreads(): Int = Runtime.getRuntime().availableProcessors().coerceIn(2, MAX_THREADS_CAP)

    /** Thread yang sedang dipakai untuk operasi berikutnya. */
    fun threads(): Int = currentThreads

    /** Menetapkan jumlah thread; berlaku untuk operasi berikutnya. */
    fun setThreads(n: Int) {
        currentThreads = n.coerceIn(1, maxThreads())
    }

    fun engine(): FfiEngine = FfiEngine(currentThreads.toUInt())
}
