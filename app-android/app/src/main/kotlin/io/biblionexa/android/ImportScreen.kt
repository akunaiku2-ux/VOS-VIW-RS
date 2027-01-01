package io.biblionexa.android

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import uniffi.bibsna_ffi.FfiCancellationToken
import uniffi.bibsna_ffi.FfiException
import java.nio.ByteBuffer
import java.nio.charset.CodingErrorAction
import java.nio.charset.StandardCharsets

/** Format impor makalah (urutan = pilihan di layar); kunci sesuai FFI. */
private val FORMATS = listOf(
    "RIS" to "ris",
    "BibTeX" to "bibtex",
    "MEDLINE (.nbib)" to "medline",
    "EndNote tagged" to "endnote_tagged",
    "PubMed XML" to "pubmed_xml",
    "EndNote XML" to "endnote_xml",
    "CSV (Scopus / WoS / Dimensions)" to "csv",
)

/** Indeks format dari ekstensi berkas; null bila tidak dikenali. */
private fun formatIndexFor(fileName: String?): Int? {
    val ext = fileName?.substringAfterLast('.', "")?.lowercase() ?: return null
    return when (ext) {
        "ris" -> 0
        "bib" -> 1
        "nbib" -> 2
        "enw" -> 3
        "xml" -> 4
        "csv" -> 6
        else -> null
    }
}

/** Ringkasan impor dari `import_papers_summary_json` (serde snake_case). */
private data class ImportSummary(
    val papers: Int,
    val rowsRead: Int,
    val valid: Int,
    val rejected: Int,
    val warnings: Int,
)

private sealed interface ImportPhase {
    data object Idle : ImportPhase
    data object Running : ImportPhase
    data object Cancelled : ImportPhase
    data class Done(val summary: ImportSummary) : ImportPhase
    data class Failed(val reason: String) : ImportPhase
    data object EncodingError : ImportPhase

    /** Tinjauan duplikat per pasangan (ADR-0028); `papersJson` adalah hasil impor sebelum dedup. */
    data class Review(
        val summary: ImportSummary,
        val papersJson: String,
        val auditArray: String,
        val candidates: List<DedupCandidate>,
        val choices: List<DedupChoice>,
    ) : ImportPhase
}

private fun displayName(context: Context, uri: Uri): String? =
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
        ?: uri.lastPathSegment

/** Membaca berkas sebagai UTF-8 ketat; byte tak valid dilaporkan, tidak diganti diam-diam. */
private fun readUtf8Strict(context: Context, uri: Uri): String? {
    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: return null
    return try {
        StandardCharsets.UTF_8.newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(bytes))
            .toString()
    } catch (e: java.nio.charset.CharacterCodingException) {
        null
    }
}

private fun parseSummary(json: String): ImportSummary {
    val doc = JSONObject(json)
    val report = doc.getJSONObject("report")
    return ImportSummary(
        papers = doc.optInt("paper_count"),
        rowsRead = report.optInt("rows_read"),
        valid = report.optInt("records_valid"),
        rejected = report.optInt("records_rejected"),
        warnings = report.optInt("records_with_warnings"),
    )
}

/**
 * Layar Import (A-01, bagian impor berkas). Berkas dipilih lewat SAF, dibaca
 * sebagai UTF-8 ketat, lalu diimpor lewat FFI dengan token pembatalan.
 * Menyimpan proyek dilakukan di tab Projects; pemetaan kolom kustom belum ada
 * (menunggu API FFI, lihat handoff `ui-to-core`).
 */
@Composable
internal fun ImportScreen(onImported: (String) -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var fileName by remember { mutableStateOf<String?>(null) }
    var content by remember { mutableStateOf<String?>(null) }
    var formatIndex by remember { mutableIntStateOf(0) }
    var formatGuessed by remember { mutableStateOf(true) }
    var phase by remember { mutableStateOf<ImportPhase>(ImportPhase.Idle) }
    var activeToken by remember { mutableStateOf<FfiCancellationToken?>(null) }
    // Pemetaan kolom CSV (A-01): kolom dan field per kolom, dari pratinjau FFI.
    var csvHeaders by remember { mutableStateOf<List<String>>(emptyList()) }
    var csvFields by remember { mutableStateOf<List<String?>>(emptyList()) }
    var csvRowsRead by remember { mutableIntStateOf(-1) }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val name = displayName(context, uri)
        fileName = name
        val guessed = formatIndexFor(name)
        formatGuessed = guessed != null
        formatIndex = guessed ?: formatIndex
        val text = readUtf8Strict(context, uri)
        content = text
        phase = if (text == null) ImportPhase.EncodingError else ImportPhase.Idle
    }

    // Pratinjau CSV: ambil header dan pemetaan otomatis saat berkas CSV dimuat.
    LaunchedEffect(content, formatIndex) {
        val text = content
        if (text == null || FORMATS[formatIndex].second != "csv") {
            csvHeaders = emptyList()
            csvFields = emptyList()
            csvRowsRead = -1
            return@LaunchedEffect
        }
        val json = withContext(Dispatchers.Default) {
            runCatching { EngineConfig.engine().previewCsvImportJson(text, "scopus", null, 5u) }.getOrNull()
        } ?: return@LaunchedEffect
        val (headers, fields) = parseCsvPreview(json)
        csvHeaders = headers
        csvFields = fields
        csvRowsRead = JSONObject(json).getJSONObject("report").optInt("rows_read", -1)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Text(
            text = stringResource(R.string.import_title),
            style = MaterialTheme.typography.headlineSmall,
        )
        OutlinedButton(
            onClick = { picker.launch(arrayOf("*/*")) },
            modifier = Modifier.padding(top = 12.dp),
        ) {
            Text(stringResource(R.string.import_pick))
        }
        fileName?.let { name ->
            Text(
                text = stringResource(R.string.import_loaded, name),
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(top = 8.dp),
            )
        }
        if (fileName != null && !formatGuessed) {
            Text(
                text = stringResource(R.string.import_format_unknown),
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(top = 4.dp),
            )
        }

        Text(
            text = stringResource(R.string.import_format),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 16.dp),
        )
        FORMATS.forEachIndexed { index, (label, _) ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .selectable(
                        selected = index == formatIndex,
                        onClick = { formatIndex = index },
                        role = Role.RadioButton,
                    )
                    .padding(vertical = 4.dp),
            ) {
                RadioButton(selected = index == formatIndex, onClick = null)
                Text(text = label, modifier = Modifier.padding(start = 8.dp))
            }
        }

        val text = content
        val running = phase == ImportPhase.Running
        if (csvHeaders.isNotEmpty()) {
            CsvMappingEditor(
                headers = csvHeaders,
                fields = csvFields,
                onFieldChange = { i, field ->
                    csvFields = csvFields.toMutableList().also { it[i] = field }
                },
            )
            if (csvRowsRead >= 0) {
                Text(
                    text = stringResource(R.string.import_csv_rows_read, csvRowsRead),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
        }
        Row(modifier = Modifier.padding(top = 16.dp)) {
            Button(
                enabled = text != null && !running,
                onClick = {
                    val input = text ?: return@Button
                    val key = FORMATS[formatIndex].second
                    // CSV: impor dengan pemetaan yang sedang dipilih; format lain: jalur otomatis.
                    val mappingJson = if (key == "csv" && csvHeaders.isNotEmpty()) {
                        buildCsvMappingJson(csvHeaders, csvFields)
                    } else {
                        null
                    }
                    val token = FfiCancellationToken()
                    activeToken = token
                    phase = ImportPhase.Running
                    scope.launch {
                        val result = withContext(Dispatchers.Default) {
                            runCatching {
                                if (mappingJson != null) {
                                    EngineConfig.engine().importPapersMappedJsonCancellable(
                                        input,
                                        "scopus",
                                        mappingJson,
                                        token,
                                    )
                                } else {
                                    EngineConfig.engine().importPapersSummaryJsonCancellable(
                                        input,
                                        key,
                                        "scopus",
                                        token,
                                    )
                                }
                            }
                        }
                        activeToken = null
                        val json = result.getOrElse { e ->
                            phase = if (e is FfiException.Cancelled) {
                                ImportPhase.Cancelled
                            } else {
                                ImportPhase.Failed(e.message ?: e::class.java.simpleName)
                            }
                            return@launch
                        }
                        val summary = parseSummary(json)
                        val papersJson = JSONObject(json).getJSONArray("papers").toString()
                        // Kandidat dedup dari CORE (`deduplicate_candidates_json`), lalu tinjauan per pasangan.
                        val candidatesToken = FfiCancellationToken()
                        activeToken = candidatesToken
                        val candidatesResult = withContext(Dispatchers.Default) {
                            runCatching {
                                EngineConfig.engine().deduplicateCandidatesJsonCancellable(
                                    papersJson,
                                    null,
                                    candidatesToken,
                                )
                            }
                        }
                        activeToken = null
                        val candidatesDoc = candidatesResult.getOrElse { e ->
                            phase = if (e is FfiException.Cancelled) {
                                ImportPhase.Cancelled
                            } else {
                                ImportPhase.Failed(e.message ?: e::class.java.simpleName)
                            }
                            return@launch
                        }
                        val candidates = parseCandidates(candidatesDoc)
                        if (candidates.isEmpty()) {
                            onImported(papersJson)
                            phase = ImportPhase.Done(summary)
                        } else {
                            phase = ImportPhase.Review(
                                summary = summary,
                                papersJson = papersJson,
                                auditArray = candidateAuditArray(candidatesDoc),
                                candidates = candidates,
                                choices = defaultChoices(candidates.size),
                            )
                        }
                    }
                },
            ) {
                Text(stringResource(R.string.import_start))
            }
            if (running) {
                OutlinedButton(
                    onClick = { activeToken?.cancel() },
                    modifier = Modifier.padding(start = 8.dp),
                ) {
                    Text(stringResource(R.string.import_cancel))
                }
            }
        }

        val status = when (val p = phase) {
            ImportPhase.Idle -> null
            ImportPhase.Running -> stringResource(R.string.import_running)
            ImportPhase.Cancelled -> stringResource(R.string.import_cancelled)
            ImportPhase.EncodingError -> stringResource(R.string.import_encoding_error)
            is ImportPhase.Failed -> stringResource(R.string.import_failed, p.reason)
            is ImportPhase.Review -> stringResource(R.string.dedup_review_status, p.candidates.size)
            is ImportPhase.Done -> stringResource(
                R.string.import_summary,
                p.summary.papers,
                p.summary.rowsRead,
                p.summary.valid,
                p.summary.rejected,
                p.summary.warnings,
            )
        }
        status?.let {
            Text(
                text = it,
                style = MaterialTheme.typography.bodyLarge,
                modifier = Modifier.padding(top = 16.dp),
            )
        }

        val review = phase as? ImportPhase.Review
        if (review != null) {
            DedupReviewPanel(
                review = review,
                running = running,
                onChoice = { index, choice ->
                    val current = phase as? ImportPhase.Review
                    if (current != null) {
                        phase = current.copy(
                            choices = current.choices.toMutableList().also { it[index] = choice },
                        )
                    }
                },
                onApply = {
                    val token = FfiCancellationToken()
                    activeToken = token
                    phase = ImportPhase.Running
                    val decisions = buildDecisionsJson(review.candidates, review.choices)
                    scope.launch {
                        val result = withContext(Dispatchers.Default) {
                            runCatching {
                                EngineConfig.engine().deduplicateWithDecisionsJsonCancellable(
                                    review.papersJson,
                                    review.auditArray,
                                    decisions,
                                    null,
                                    token,
                                )
                            }
                        }
                        activeToken = null
                        phase = result.fold(
                            onSuccess = { json ->
                                val papers = JSONObject(json).getJSONArray("papers")
                                onImported(papers.toString())
                                ImportPhase.Done(review.summary.copy(papers = papers.length()))
                            },
                            onFailure = { e ->
                                if (e is FfiException.Cancelled) {
                                    ImportPhase.Cancelled
                                } else {
                                    ImportPhase.Failed(e.message ?: e::class.java.simpleName)
                                }
                            },
                        )
                    }
                },
            )
        }
    }
}

/**
 * Tinjauan duplikat (A-01, ADR-0028): tiap pasangan kandidat memilih Gabung / Pisah / Tunda.
 * Default Gabung. Pasangan di luar [MAX_REVIEW_PAIRS] tetap Gabung dan diberi catatan.
 */
@Composable
private fun DedupReviewPanel(
    review: ImportPhase.Review,
    running: Boolean,
    onChoice: (Int, DedupChoice) -> Unit,
    onApply: () -> Unit,
) {
    val shown = minOf(review.candidates.size, MAX_REVIEW_PAIRS)
    Column(modifier = Modifier.padding(top = 16.dp)) {
        Text(
            text = stringResource(R.string.dedup_review_title),
            style = MaterialTheme.typography.titleMedium,
        )
        for (i in 0 until shown) {
            val c = review.candidates[i]
            Text(
                text = stringResource(R.string.dedup_pair, c.recordA, c.recordB, c.strategy),
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(top = 8.dp),
            )
            Row {
                listOf(
                    DedupChoice.MERGE to R.string.dedup_merge,
                    DedupChoice.SPLIT to R.string.dedup_split,
                    DedupChoice.DEFER to R.string.dedup_defer,
                ).forEach { (choice, label) ->
                    Row(
                        modifier = Modifier
                            .selectable(
                                selected = review.choices[i] == choice,
                                onClick = { onChoice(i, choice) },
                                role = Role.RadioButton,
                            )
                            .padding(end = 12.dp),
                    ) {
                        RadioButton(selected = review.choices[i] == choice, onClick = null)
                        Text(text = stringResource(label), modifier = Modifier.padding(start = 4.dp))
                    }
                }
            }
        }
        if (review.candidates.size > shown) {
            Text(
                text = stringResource(R.string.dedup_limit_note, shown),
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(top = 8.dp),
            )
        }
        Button(
            enabled = !running,
            onClick = onApply,
            modifier = Modifier.padding(top = 12.dp),
        ) {
            Text(stringResource(R.string.dedup_apply))
        }
    }
}
