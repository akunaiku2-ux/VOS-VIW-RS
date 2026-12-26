package io.biblionexa.android

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.OutlinedTextField
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Slider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import kotlin.math.roundToInt
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Satu baris hasil self-check engine (master §18). */
private data class CheckRow(val name: String, val passed: Boolean, val detail: String)

/** Keadaan layar Settings; dihitung di luar main thread (FFI v1 sinkron). */
private sealed interface SettingsState {
    data object Loading : SettingsState
    data class Ready(
        val core: String,
        val contract: String,
        val sqlite: String,
        val passed: Boolean,
        val checks: List<CheckRow>,
    ) : SettingsState
    data class Failed(val reason: String) : SettingsState
}

/**
 * Layar Settings (A-05): preferensi sesi (tema, bahasa, thread engine, kunci
 * API di memori, ekspor jaringan), lalu versi engine, self-check, dan lisensi.
 */
@Composable
internal fun SettingsScreen(
    prefs: AppPrefs,
    papersJson: String?,
    apiKey: String,
    onApiKeyChange: (String) -> Unit,
) {
    val state by produceState<SettingsState>(initialValue = SettingsState.Loading) {
        value = withContext(Dispatchers.Default) {
            try {
                val engine = EngineConfig.engine()
                val report = JSONObject(engine.selfCheckJson())
                val list = report.getJSONArray("checks")
                val rows = (0 until list.length()).map { i ->
                    val c = list.getJSONObject(i)
                    CheckRow(
                        name = c.getString("name"),
                        passed = c.getBoolean("passed"),
                        detail = c.optString("detail"),
                    )
                }
                SettingsState.Ready(
                    core = engine.coreVersion(),
                    contract = engine.contractVersion(),
                    sqlite = report.getString("sqlite_version"),
                    passed = report.getBoolean("passed"),
                    checks = rows,
                )
            } catch (t: Throwable) {
                SettingsState.Failed(t.message ?: t::class.java.simpleName)
            }
        }
    }

    when (val s = state) {
        SettingsState.Loading -> Text(
            text = stringResource(R.string.settings_loading),
            modifier = Modifier.padding(24.dp),
        )
        is SettingsState.Failed -> Text(
            text = stringResource(R.string.settings_failed, s.reason),
            modifier = Modifier.padding(24.dp),
        )
        is SettingsState.Ready -> LazyColumn(
            modifier = Modifier.fillMaxSize().padding(horizontal = 24.dp, vertical = 16.dp),
        ) {
            item {
                Text(
                    text = stringResource(R.string.settings_title),
                    style = MaterialTheme.typography.headlineSmall,
                )
                PreferencesSection(prefs, papersJson, apiKey, onApiKeyChange)
                Text(
                    text = stringResource(R.string.settings_engine_heading),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(top = 16.dp),
                )
                Text(
                    text = stringResource(R.string.engine_ready, s.core, s.contract, s.sqlite),
                    style = MaterialTheme.typography.bodyLarge,
                )
                Text(
                    text = stringResource(R.string.settings_selfcheck_heading),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(top = 16.dp),
                )
                Text(
                    text = if (s.passed) {
                        stringResource(R.string.engine_selfcheck_ok)
                    } else {
                        stringResource(R.string.settings_selfcheck_some_failed)
                    },
                    style = MaterialTheme.typography.bodyLarge,
                )
            }
            items(s.checks) { row ->
                Column(modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                    Text(
                        text = "${row.name}: " + if (row.passed) {
                            stringResource(R.string.settings_check_pass)
                        } else {
                            stringResource(R.string.settings_check_fail)
                        },
                        style = MaterialTheme.typography.bodyLarge,
                    )
                    if (row.detail.isNotEmpty()) {
                        Text(
                            text = row.detail,
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                }
                HorizontalDivider()
            }
            item {
                Text(
                    text = stringResource(R.string.settings_about_heading),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(top = 16.dp),
                )
                Text(
                    text = stringResource(R.string.settings_about_text),
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
    }
}

/** Bagian preferensi: tema, bahasa, thread, kunci API, dan ekspor jaringan. */
@Composable
private fun PreferencesSection(
    prefs: AppPrefs,
    papersJson: String?,
    apiKey: String,
    onApiKeyChange: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var exportFormat by remember { mutableStateOf("gexf") }
    var exportMsg by remember { mutableStateOf<String?>(null) }
    var anonymizeExport by remember { mutableStateOf(false) }
    val saveNetwork = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("*/*"),
    ) { uri ->
        if (uri != null && papersJson != null) {
            val format = exportFormat
            scope.launch {
                exportMsg = try {
                    withContext(Dispatchers.IO) {
                        val engine = EngineConfig.engine()
                        // Anonimisasi lewat FFI (kebijakan berbagi); pemetaan rahasia tidak diekspor.
                        val source = if (anonymizeExport) {
                            engine.anonymizedPapersForSharingJson(papersJson, false)
                        } else {
                            papersJson
                        }
                        val built = JSONObject(engine.buildNetworkJsonSync(source, "keyword", "{}"))
                        val text = engine.exportGraphText(built.getJSONObject("graph").toString(), format)
                        val out = context.contentResolver.openOutputStream(uri)
                            ?: error("no output stream")
                        out.use { it.write(text.toByteArray(Charsets.UTF_8)) }
                    }
                    context.getString(R.string.settings_export_done)
                } catch (t: Throwable) {
                    context.getString(R.string.settings_export_failed, t.message ?: t::class.java.simpleName)
                }
            }
        }
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = stringResource(R.string.settings_prefs_heading),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 16.dp),
        )
        Text(text = stringResource(R.string.settings_theme), style = MaterialTheme.typography.bodyLarge)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(
                0 to R.string.theme_system,
                1 to R.string.theme_light,
                2 to R.string.theme_dark,
            ).forEach { (mode, label) ->
                FilterChip(
                    selected = prefs.themeMode == mode,
                    onClick = { prefs.themeMode = mode },
                    label = { Text(stringResource(label)) },
                )
            }
        }
        Text(
            text = stringResource(R.string.settings_language),
            style = MaterialTheme.typography.bodyLarge,
            modifier = Modifier.padding(top = 8.dp),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(
                "system" to R.string.lang_system,
                "en" to R.string.lang_en,
                "id" to R.string.lang_id,
            ).forEach { (tag, label) ->
                FilterChip(
                    selected = prefs.language == tag,
                    onClick = { prefs.language = tag },
                    label = { Text(stringResource(label)) },
                )
            }
        }
        Text(
            text = stringResource(R.string.settings_threads, prefs.threads),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(top = 8.dp),
        )
        Slider(
            value = prefs.threads.toFloat(),
            onValueChange = {
                prefs.threads = it.roundToInt()
                EngineConfig.setThreads(prefs.threads)
            },
            valueRange = 1f..EngineConfig.maxThreads().toFloat(),
            steps = (EngineConfig.maxThreads() - 2).coerceAtLeast(0),
        )
        Text(
            text = stringResource(R.string.settings_threads_note),
            style = MaterialTheme.typography.bodySmall,
        )
        OutlinedTextField(
            value = apiKey,
            onValueChange = onApiKeyChange,
            label = { Text(stringResource(R.string.settings_api_key)) },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
        )
        Text(
            text = stringResource(R.string.settings_api_key_note),
            style = MaterialTheme.typography.bodySmall,
        )

        Text(
            text = stringResource(R.string.settings_export_heading),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 16.dp),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("gexf", "graphml", "vos_json").forEach { fmt ->
                FilterChip(
                    selected = exportFormat == fmt,
                    onClick = { exportFormat = fmt },
                    label = { Text(fmt) },
                )
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp)) {
            Checkbox(checked = anonymizeExport, onCheckedChange = { anonymizeExport = it })
            Text(
                text = stringResource(R.string.settings_anonymize),
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        Text(
            text = stringResource(R.string.settings_anonymize_note),
            style = MaterialTheme.typography.bodySmall,
        )
        Button(
            enabled = papersJson != null,
            onClick = { saveNetwork.launch("biblionexa-network.$exportFormat") },
            modifier = Modifier.padding(top = 8.dp),
        ) {
            Text(stringResource(R.string.settings_export_button))
        }
        Text(
            text = if (papersJson == null) {
                stringResource(R.string.settings_export_empty)
            } else {
                exportMsg ?: ""
            },
            style = MaterialTheme.typography.bodySmall,
        )
    }
}
