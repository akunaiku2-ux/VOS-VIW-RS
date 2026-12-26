package io.biblionexa.android

import uniffi.bibsna_ffi.FfiEngine

/**
 * Pengaturan engine sesi (A-05): jumlah thread rayon. Diubah dari layar
 * Settings dan dibaca setiap kali FFI dipanggil, dari thread mana pun.
 */
internal object EngineConfig {
    @Volatile
    var threads: Int = 4

    /** Engine baru dengan jumlah thread terkini. */
    fun engine(): FfiEngine = FfiEngine(threads.toUInt())
}
