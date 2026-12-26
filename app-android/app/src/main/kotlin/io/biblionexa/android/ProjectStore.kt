package io.biblionexa.android

import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Penyimpanan proyek offline (A-01, setara W-01 di Windows).
 *
 * Berkas `files/projects/<nama>.json` berisi `{"name": ..., "papers": [...]}`.
 * Kelas ini murni berkas (tanpa Context) agar bisa diuji JVM. Makalah disimpan
 * apa adanya dari keluaran `import_papers_summary_json`; tidak ada algoritma di sini.
 */
internal class ProjectEntry(val stem: String, val file: File, val bytes: Long)

/** Proyek yang sudah dimuat: nama tersimpan dan array makalah JSON. */
internal class LoadedProject(val name: String, val papersJson: String)

/** Galat proyek. [reason] adalah kunci teks ([ProjectStore.NOT_FOUND]) atau pesan teknis. */
internal class ProjectException(val reason: String) : Exception(reason)

internal object ProjectStore {
    /** Penanda berkas hilang; layar menampilkan "tidak ditemukan — cari ulang". */
    const val NOT_FOUND = "project-not-found"

    private const val MAX_NAME = 60

    /** Folder proyek di dalam penyimpanan internal aplikasi. */
    fun dir(filesDir: File): File = File(filesDir, "projects").apply { mkdirs() }

    /** Nama berkas aman dari teks bebas (huruf, angka, spasi, `-`, `_`). Sama dengan Windows. */
    fun sanitizeName(raw: String): String {
        val cleaned = raw.trim()
            .map { if (it.isLetterOrDigit() || it == ' ' || it == '-' || it == '_') it else '_' }
            .take(MAX_NAME)
            .joinToString("")
            .trim()
        return cleaned.ifEmpty { "project" }
    }

    /** Daftar proyek (`.json`), urut nama. */
    fun list(dir: File): List<ProjectEntry> =
        (dir.listFiles() ?: emptyArray())
            .filter { it.isFile && it.extension == "json" }
            .map { ProjectEntry(it.nameWithoutExtension, it, it.length()) }
            .sortedBy { it.stem }

    /** Simpan makalah sebagai proyek baru; nama bentrok diberi akhiran ` (n)`. */
    fun save(dir: File, name: String, papersJson: String): File {
        val base = sanitizeName(name)
        var target = File(dir, "$base.json")
        var n = 2
        while (target.exists()) {
            target = File(dir, "$base ($n).json")
            n++
        }
        val doc = JSONObject()
            .put("name", base)
            .put("papers", JSONArray(papersJson))
        writeAtomic(target, doc.toString())
        return target
    }

    /** Muat proyek; berkas hilang dilaporkan sebagai [NOT_FOUND]. */
    fun load(file: File): LoadedProject {
        if (!file.exists()) throw ProjectException(NOT_FOUND)
        val doc = JSONObject(file.readText(Charsets.UTF_8))
        return LoadedProject(
            name = doc.getString("name"),
            papersJson = doc.getJSONArray("papers").toString(),
        )
    }

    /** Duplikat: salin makalah ke proyek baru bernama `<nama> copy`. */
    fun duplicate(dir: File, file: File): File {
        val loaded = load(file)
        return save(dir, "${file.nameWithoutExtension} copy", loaded.papersJson)
    }

    /** Hapus berkas proyek; berkas yang sudah hilang dilaporkan sebagai [NOT_FOUND]. */
    fun delete(file: File) {
        if (!file.exists()) throw ProjectException(NOT_FOUND)
        if (!file.delete()) throw ProjectException("cannot delete ${file.name}")
    }

    /** Tulis ke berkas sementara lalu ganti nama, agar berkas tidak pernah setengah jadi. */
    private fun writeAtomic(target: File, text: String) {
        val tmp = File(target.parentFile, "${target.name}.tmp")
        tmp.writeText(text, Charsets.UTF_8)
        if (!tmp.renameTo(target)) {
            tmp.delete()
            throw ProjectException("cannot write ${target.name}")
        }
    }
}
