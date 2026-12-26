package io.biblionexa.android

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import uniffi.bibsna_ffi.FfiEngine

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
 * Layar Settings (A-05) yang sudah didukung engine: versi, hasil self-check,
 * dan informasi lisensi. Kontrol tema/bahasa/thread menyusul; belum ditampilkan
 * di sini agar tidak ada kontrol yang tidak berfungsi.
 */
@Composable
internal fun SettingsScreen() {
    val state by produceState<SettingsState>(initialValue = SettingsState.Loading) {
        value = withContext(Dispatchers.Default) {
            try {
                val engine = FfiEngine(4u)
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
