package io.biblionexa.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * UI-HC-09: himpunan kunci dan placeholder EN dan ID harus sama persis.
 * Gradle menjalankan tes dengan direktori kerja modul `app/`.
 */
class I18nParityTest {
    private val pattern = Regex("""<string name="([^"]+)"[^>]*>(.*?)</string>""", RegexOption.DOT_MATCHES_ALL)

    private fun load(path: String): Map<String, String> {
        val text = File(path).readText(Charsets.UTF_8)
        return pattern.findAll(text).associate { it.groupValues[1] to it.groupValues[2] }
    }

    private fun placeholders(value: String): List<String> =
        Regex("""%(\d+\$)?[sd]""").findAll(value).map { it.value }.toList()

    @Test
    fun keysMatchBetweenEnglishAndIndonesian() {
        val en = load("src/main/res/values/strings.xml")
        val id = load("src/main/res/values-in/strings.xml")
        assertTrue("EN kosong, cek jalur tes", en.isNotEmpty())
        assertEquals(en.keys.sorted(), id.keys.sorted())
    }

    @Test
    fun placeholdersMatchPerKey() {
        val en = load("src/main/res/values/strings.xml")
        val id = load("src/main/res/values-in/strings.xml")
        for ((key, value) in en) {
            assertEquals("placeholder beda untuk $key", placeholders(value), placeholders(id.getValue(key)))
        }
    }
}
