package io.biblionexa.android

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OpenAlexParseTest {
    private fun envelope(count: Int, partial: Boolean = false): String {
        val records = JSONArray()
        for (i in 0 until count) {
            records.put(
                JSONObject()
                    .put("id", "W$i")
                    .put("title", "Paper $i")
                    .put("publication_year", 2020)
                    .put("authors", JSONArray().put("Author $i")),
            )
        }
        return JSONObject()
            .put("records", records)
            .put("partial", partial)
            .put("pages_fetched", 1)
            .put("total_count", count.toLong())
            .toString()
    }

    @Test
    fun parsesRecordsAndMetadata() {
        val d = parseFetch(envelope(3, partial = true))
        assertEquals(3, d.records.size)
        assertEquals("Paper 0", d.records[0].title)
        assertEquals(2020, d.records[0].year)
        assertEquals(1, d.pages)
        assertEquals(3L, d.total)
        assertTrue(d.partial)
    }

    @Test
    fun papersJsonKeepsRawRecordsForMapAndStats() {
        val d = parseFetch(envelope(2))
        val arr = JSONArray(d.papersJson)
        assertEquals(2, arr.length())
        assertEquals("W1", arr.getJSONObject(1).getString("id"))
        assertFalse(arr.getJSONObject(0).has("records"))
    }

    @Test
    fun papersJsonIsCappedAtMaxNodes() {
        val d = parseFetch(envelope(OA_MAX_NODES + 5))
        assertEquals(OA_MAX_NODES, JSONArray(d.papersJson).length())
    }
}
