package io.biblionexa.android

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.json.JSONArray
import org.json.JSONObject

/**
 * Nama field kanonik yang diterima pemetaan CSV (A-01). Harus sama dengan
 * `Canon::field_name` di `bibsna-ingest` (core); tes paritas menjaganya.
 */
internal val CSV_FIELDS: List<String> = listOf(
    "title", "authors", "affiliations", "publication_year", "doi", "abstract",
    "author_keywords", "index_keywords", "cited_by_count", "source", "volume",
    "issue", "pages", "first_page", "last_page", "issn", "isbn", "pmid", "pmcid",
    "openalex_id", "scopus_eid", "wos_id", "language", "countries", "document_type",
    "publisher", "url", "references", "funding", "corresponding_author",
)

/** JSON mapping untuk `import_papers_mapped_json`: `[{"column", "field"|null}]`. */
internal fun buildCsvMappingJson(headers: List<String>, fields: List<String?>): String {
    val arr = JSONArray()
    headers.forEachIndexed { i, header ->
        arr.put(
            JSONObject()
                .put("column", header)
                .put("field", fields.getOrNull(i) ?: JSONObject.NULL),
        )
    }
    return arr.toString()
}

/** Membaca `headers` dan `mapping` dari envelope `preview_csv_import_json`. */
internal fun parseCsvPreview(json: String): Pair<List<String>, List<String?>> {
    val doc = JSONObject(json)
    val headersArr = doc.getJSONArray("headers")
    val headers = (0 until headersArr.length()).map { headersArr.getString(it) }
    val mapArr = doc.getJSONArray("mapping")
    val fields = (0 until mapArr.length()).map { i ->
        val entry = mapArr.getJSONObject(i)
        if (entry.isNull("field")) null else entry.getString("field")
    }
    return headers to fields
}

/** Editor pemetaan kolom: satu baris per kolom CSV dengan pilihan field. */
@Composable
internal fun CsvMappingEditor(
    headers: List<String>,
    fields: List<String?>,
    onFieldChange: (Int, String?) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
        Text(
            text = stringResource(R.string.import_csv_mapping_title),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            text = stringResource(R.string.import_csv_mapping_note),
            style = MaterialTheme.typography.bodySmall,
        )
        headers.forEachIndexed { i, header ->
            CsvMappingRow(
                header = header,
                field = fields.getOrNull(i),
                onFieldChange = { onFieldChange(i, it) },
            )
        }
    }
}

@Composable
private fun CsvMappingRow(header: String, field: String?, onFieldChange: (String?) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
    ) {
        Text(text = header, modifier = Modifier.padding(end = 8.dp, top = 12.dp))
        Column {
            OutlinedButton(onClick = { expanded = true }) {
                Text(field ?: stringResource(R.string.import_csv_unmapped))
            }
            DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.import_csv_unmapped)) },
                    onClick = {
                        onFieldChange(null)
                        expanded = false
                    },
                )
                CSV_FIELDS.forEach { name ->
                    DropdownMenuItem(
                        text = { Text(name) },
                        onClick = {
                            onFieldChange(name)
                            expanded = false
                        },
                    )
                }
            }
        }
    }
}
