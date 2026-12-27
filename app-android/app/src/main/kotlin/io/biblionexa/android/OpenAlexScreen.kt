package io.biblionexa.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** Ukuran halaman satu permintaan OpenAlex (ringan; batas total dijaga core). */
private val OA_PER_PAGE: UInt = 25u

private const val OA_NONE = "—"

internal data class OaRecord(val title: String?, val year: Int?)

/** Batas node peta ringkas dari OpenAlex (A-02). */
internal const val OA_MAX_NODES = 1000

internal data class OaFetch(
    val records: List<OaRecord>,
    val partial: Boolean,
    val pages: Int,
    val total: Long?,
    /** Rekaman mentah (JSON array PaperRecord) untuk peta & statistik, maks [OA_MAX_NODES]. */
    val papersJson: String,
    /** Cursor halaman berikutnya dari OpenAlex; null bila sudah habis. */
    val nextCursor: String?,
)

private sealed interface OaState {
    data object Idle : OaState
    data object Busy : OaState
    data object Valid : OaState
    data class Failed(val reason: String) : OaState
    data class Results(val data: OaFetch, val query: String) : OaState
}

/** Membaca envelope `execute_oql_json` (serde snake_case). */
internal fun parseFetch(json: String): OaFetch {
    val doc = JSONObject(json)
    val arr = doc.getJSONArray("records")
    val records = (0 until arr.length()).map { i ->
        val r = arr.getJSONObject(i)
        OaRecord(
            title = if (r.isNull("title")) null else r.getString("title"),
            year = if (r.isNull("publication_year")) null else r.getInt("publication_year"),
        )
    }
    val capped = JSONArray()
    for (i in 0 until minOf(arr.length(), OA_MAX_NODES)) capped.put(arr.get(i))
    return OaFetch(
        records = records,
        partial = doc.getBoolean("partial"),
        pages = doc.getInt("pages_fetched"),
        total = if (doc.isNull("total_count")) null else doc.getLong("total_count"),
        papersJson = capped.toString(),
        nextCursor = if (doc.isNull("next_cursor")) null else doc.getString("next_cursor"),
    )
}

/** Menggabungkan halaman berikutnya ke hasil sebelumnya; batas [OA_MAX_NODES] dijaga. */
internal fun mergeFetch(prev: OaFetch, page: OaFetch): OaFetch {
    val arr = JSONArray(prev.papersJson)
    val add = JSONArray(page.papersJson)
    for (i in 0 until add.length()) {
        if (arr.length() >= OA_MAX_NODES) break
        arr.put(add.get(i))
    }
    return OaFetch(
        records = (prev.records + page.records).take(OA_MAX_NODES),
        partial = prev.partial || page.partial,
        pages = prev.pages + page.pages,
        total = page.total ?: prev.total,
        papersJson = arr.toString(),
        nextCursor = page.nextCursor,
    )
}

/**
 * Layar OpenAlex (A-02): Validate (gratis) dan ambil satu halaman. Kunci API
 * opsional hanya hidup di memori sesi ([apiKey] dipegang pemanggil) dan hanya
 * dikirim saat tombol ditekan (ADR-0104). Tidak ada permintaan saat dibuka.
 */
@Composable
internal fun OpenAlexScreen(
    apiKey: String,
    onApiKeyChange: (String) -> Unit,
    onImported: (String) -> Unit,
) {
    var query by remember { mutableStateOf("") }
    var state by remember { mutableStateOf<OaState>(OaState.Idle) }
    val scope = rememberCoroutineScope()
    val key: String? = apiKey.trim().ifEmpty { null }
    val busy = state == OaState.Busy

    /** Halaman OpenAlex berikutnya (A-02) memakai cursor dari envelope sebelumnya. */
    fun fetchNext(prev: OaFetch, q: String) {
        state = OaState.Busy
        scope.launch {
            state = try {
                val json = withContext(Dispatchers.IO) {
                    EngineConfig.engine().executeOqlJson(q, OA_PER_PAGE, prev.nextCursor, key)
                }
                OaState.Results(mergeFetch(prev, parseFetch(json)), q)
            } catch (t: Throwable) {
                OaState.Failed(t.message ?: t::class.java.simpleName)
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Text(text = stringResource(R.string.openalex_title), style = MaterialTheme.typography.headlineSmall)
        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            label = { Text(stringResource(R.string.openalex_query_label)) },
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            minLines = 2,
        )
        OutlinedTextField(
            value = apiKey,
            onValueChange = onApiKeyChange,
            label = { Text(stringResource(R.string.openalex_key_label)) },
            supportingText = { Text(stringResource(R.string.openalex_key_note)) },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
        )
        Row(
            modifier = Modifier.padding(top = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedButton(
                enabled = query.isNotBlank() && !busy,
                onClick = {
                    val q = query.trim()
                    state = OaState.Busy
                    scope.launch {
                        state = try {
                            withContext(Dispatchers.IO) { EngineConfig.engine().validateOqlJson(q, key) }
                            OaState.Valid
                        } catch (t: Throwable) {
                            OaState.Failed(t.message ?: t::class.java.simpleName)
                        }
                    }
                },
            ) { Text(stringResource(R.string.openalex_validate)) }
            Button(
                enabled = query.isNotBlank() && !busy,
                onClick = {
                    val q = query.trim()
                    state = OaState.Busy
                    scope.launch {
                        state = try {
                            val json = withContext(Dispatchers.IO) {
                                EngineConfig.engine().executeOqlJson(q, OA_PER_PAGE, null, key)
                            }
                            OaState.Results(parseFetch(json), q)
                        } catch (t: Throwable) {
                            OaState.Failed(t.message ?: t::class.java.simpleName)
                        }
                    }
                },
            ) { Text(stringResource(R.string.openalex_fetch)) }
        }

        when (val s = state) {
            OaState.Idle -> Text(
                text = stringResource(R.string.openalex_idle),
                modifier = Modifier.padding(top = 16.dp),
            )
            OaState.Busy -> Text(
                text = stringResource(R.string.openalex_busy),
                modifier = Modifier.padding(top = 16.dp),
            )
            OaState.Valid -> Text(
                text = stringResource(R.string.openalex_valid),
                modifier = Modifier.padding(top = 16.dp),
            )
            is OaState.Failed -> Text(
                text = stringResource(R.string.openalex_failed, s.reason),
                modifier = Modifier.padding(top = 16.dp),
            )
            is OaState.Results -> OaResults(
                d = s.data,
                onImported = onImported,
                onNext = if (s.data.nextCursor != null && s.data.records.size < OA_MAX_NODES) {
                    { fetchNext(s.data, s.query) }
                } else {
                    null
                },
            )
        }
    }
}

@Composable
private fun OaResults(d: OaFetch, onImported: (String) -> Unit, onNext: (() -> Unit)?) {
    var used by remember { mutableStateOf(false) }
    Column(modifier = Modifier.padding(top = 16.dp)) {
        Text(
            text = stringResource(
                R.string.openalex_results,
                d.records.size,
                d.pages,
                d.total?.toString() ?: OA_NONE,
            ),
            style = MaterialTheme.typography.titleMedium,
        )
        if (d.partial) {
            Text(text = stringResource(R.string.openalex_partial))
        }
        if (d.records.isEmpty()) {
            Text(text = stringResource(R.string.openalex_empty))
        }
        if (d.records.isNotEmpty()) {
            Button(
                onClick = {
                    onImported(d.papersJson)
                    used = true
                },
                modifier = Modifier.padding(top = 8.dp),
            ) { Text(stringResource(R.string.openalex_use)) }
            if (used) {
                Text(text = stringResource(R.string.openalex_used), modifier = Modifier.padding(top = 4.dp))
            }
        }
        onNext?.let { next ->
            OutlinedButton(onClick = next, modifier = Modifier.padding(top = 8.dp)) {
                Text(stringResource(R.string.openalex_next))
            }
        }
        d.records.forEach { r ->
            Text(
                text = "${r.title ?: stringResource(R.string.openalex_no_title)} (${r.year ?: OA_NONE})",
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(vertical = 4.dp),
            )
        }
    }
}

/** Tab Impor: pilihan "Berkas" (ImportScreen) atau "OpenAlex". */
@Composable
internal fun ImportHub(
    initialSub: Int = 0,
    onImported: (String) -> Unit,
    apiKey: String,
    onApiKeyChange: (String) -> Unit,
) {
    var sub by remember { mutableIntStateOf(initialSub) }
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            FilterChip(
                selected = sub == 0,
                onClick = { sub = 0 },
                label = { Text(stringResource(R.string.import_tab_file)) },
            )
            FilterChip(
                selected = sub == 1,
                onClick = { sub = 1 },
                label = { Text(stringResource(R.string.import_tab_openalex)) },
            )
        }
        Box(modifier = Modifier.weight(1f)) {
            if (sub == 0) {
                ImportScreen(onImported = onImported)
            } else {
                OpenAlexScreen(apiKey = apiKey, onApiKeyChange = onApiKeyChange, onImported = onImported)
            }
        }
    }
}
