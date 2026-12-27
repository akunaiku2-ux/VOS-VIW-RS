package io.biblionexa.android

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class CsvMappingTest {
    @Test
    fun buildsMappingJsonWithNullForUnmappedColumns() {
        val json = buildCsvMappingJson(listOf("Title", "Notes"), listOf("title", null))
        val arr = JSONArray(json)
        assertEquals(2, arr.length())
        assertEquals("Title", arr.getJSONObject(0).getString("column"))
        assertEquals("title", arr.getJSONObject(0).getString("field"))
        assertTrue(arr.getJSONObject(1).isNull("field"))
    }

    @Test
    fun parsesPreviewHeadersAndMapping() {
        val preview = JSONObject()
            .put("headers", JSONArray().put("Title").put("Foo"))
            .put("mapping", JSONArray()
                .put(JSONObject().put("column", "Title").put("field", "title"))
                .put(JSONObject().put("column", "Foo").put("field", JSONObject.NULL)))
            .toString()
        val (headers, fields) = parseCsvPreview(preview)
        assertEquals(listOf("Title", "Foo"), headers)
        assertEquals(listOf("title", null), fields)
    }

    @Test
    fun fieldListMatchesCoreCanonicalNames() {
        // Paritas dengan `Canon::field_name` di bibsna-ingest (biblio.rs).
        val core = File("../../rust/crates/bibsna-ingest/src/biblio.rs").takeIf { it.exists() }
            ?: File("../../../../rust/crates/bibsna-ingest/src/biblio.rs")
        val source = core.readText()
        val names = Regex("""Canon::\w+ => "([a-z_]+)"""").findAll(source).map { it.groupValues[1] }.toSet()
        assertEquals(names, CSV_FIELDS.toSet())
    }
}
