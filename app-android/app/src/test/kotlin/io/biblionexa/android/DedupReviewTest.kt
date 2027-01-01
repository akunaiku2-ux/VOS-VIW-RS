package io.biblionexa.android

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DedupReviewTest {
    private val candidatesDoc = JSONObject()
        .put(
            "audit",
            JSONArray()
                .put(
                    JSONObject()
                        .put("record_a", "W1")
                        .put("record_b", "W2")
                        .put("similarity", 0.97)
                        .put("strategy", "doi")
                        .put("matched_identifiers", JSONArray())
                        .put("field_conflicts", JSONArray())
                        .put("fusion_decisions", JSONArray()),
                )
                .put(
                    JSONObject()
                        .put("record_a", "W3")
                        .put("record_b", "W4")
                        .put("similarity", 0.8)
                        .put("strategy", "title")
                        .put("matched_identifiers", JSONArray())
                        .put("field_conflicts", JSONArray())
                        .put("fusion_decisions", JSONArray()),
                ),
        )
        .toString()

    @Test
    fun parsesCandidatesInCoreOrder() {
        val list = parseCandidates(candidatesDoc)
        assertEquals(2, list.size)
        assertEquals(DedupCandidate("W1", "W2", 0.97, "doi"), list[0])
        assertEquals("W4", list[1].recordB)
    }

    @Test
    fun defaultChoicesAreMerge() {
        assertEquals(listOf(DedupChoice.MERGE, DedupChoice.MERGE), defaultChoices(2))
    }

    @Test
    fun auditArrayKeepsCoreFields() {
        val arr = JSONArray(candidateAuditArray(candidatesDoc))
        assertEquals(2, arr.length())
        assertEquals("doi", arr.getJSONObject(0).getString("strategy"))
    }

    @Test
    fun decisionsJsonIsAlignedAndCarriesAuditIndex() {
        val candidates = parseCandidates(candidatesDoc)
        val json = buildDecisionsJson(candidates, listOf(DedupChoice.SPLIT, DedupChoice.DEFER))
        val arr = JSONArray(json)
        assertEquals(2, arr.length())
        val first = arr.getJSONObject(0)
        assertEquals("W1", first.getString("record_a"))
        assertEquals("W2", first.getString("record_b"))
        assertEquals("split", first.getString("decision"))
        assertEquals(0, first.getInt("audit_index"))
        assertEquals("defer", arr.getJSONObject(1).getString("decision"))
        assertEquals(1, arr.getJSONObject(1).getInt("audit_index"))
    }

    @Test
    fun decisionKeysMatchCoreSerialization() {
        assertEquals(listOf("merge", "split", "defer"), DedupChoice.values().map { it.key })
    }

    @Test
    fun rejectsMisalignedChoices() {
        val candidates = parseCandidates(candidatesDoc)
        val failed = runCatching { buildDecisionsJson(candidates, listOf(DedupChoice.MERGE)) }
        assertTrue(failed.isFailure)
    }

    @Test
    fun emptyAuditYieldsNoCandidates() {
        assertTrue(parseCandidates("""{"audit":[]}""").isEmpty())
    }
}
