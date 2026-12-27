package io.biblionexa.android

import org.json.JSONArray
import org.json.JSONObject

/**
 * Keputusan per pasangan kandidat dedup (ADR-0028). Kunci sesuai serialisasi CORE:
 * `merge`, `split`, `defer`. Hanya `merge` yang menggabungkan pasangan.
 */
internal enum class DedupChoice(val key: String) {
    MERGE("merge"),
    SPLIT("split"),
    DEFER("defer"),
}

/** Satu kandidat dari `deduplicate_candidates_json` (`DedupAuditEntry`, snake_case). */
internal data class DedupCandidate(
    val recordA: String,
    val recordB: String,
    val similarity: Double,
    val strategy: String,
)

/** Batas pasangan yang ditampilkan untuk ditinjau; selebihnya tetap digabung (sama dengan Windows). */
internal const val MAX_REVIEW_PAIRS = 200

/** Array `audit` dari envelope `{ "audit": [...] }`, siap dikirim sebagai `audit_json`. */
internal fun candidateAuditArray(candidatesDoc: String): String =
    JSONObject(candidatesDoc).getJSONArray("audit").toString()

/** Kandidat dari envelope `{ "audit": [...] }`; urutannya sama dengan audit CORE. */
internal fun parseCandidates(candidatesDoc: String): List<DedupCandidate> {
    val arr = JSONObject(candidatesDoc).getJSONArray("audit")
    return List(arr.length()) { i ->
        val entry = arr.getJSONObject(i)
        DedupCandidate(
            recordA = entry.getString("record_a"),
            recordB = entry.getString("record_b"),
            similarity = entry.optDouble("similarity", 0.0),
            strategy = entry.optString("strategy", ""),
        )
    }
}

/** Pilihan awal: semua pasangan digabung, seperti jalur otomatis dan Windows. */
internal fun defaultChoices(count: Int): List<DedupChoice> = List(count) { DedupChoice.MERGE }

/**
 * JSON `DedupPairDecision` untuk `deduplicate_with_decisions_json`. Setiap entri
 * menyertakan `audit_index` agar pasangan dengan ID berulang tetap tidak ambigu.
 * `choices` harus sejajar dengan `candidates`.
 */
internal fun buildDecisionsJson(candidates: List<DedupCandidate>, choices: List<DedupChoice>): String {
    require(candidates.size == choices.size) { "keputusan harus sejajar dengan kandidat" }
    val arr = JSONArray()
    candidates.forEachIndexed { i, c ->
        arr.put(
            JSONObject()
                .put("record_a", c.recordA)
                .put("record_b", c.recordB)
                .put("decision", choices[i].key)
                .put("audit_index", i),
        )
    }
    return arr.toString()
}
