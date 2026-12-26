package io.biblionexa.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Layar Projects (A-01, W-01 setara). Menyimpan makalah impor sebagai proyek
 * offline, membuka (menghitung ulang Stats), menduplikat, dan menghapus dengan
 * konfirmasi dua langkah. Berkas hilang → "tidak ditemukan — cari ulang".
 *
 * [footer] ditampilkan di bawah daftar (status engine).
 */
@Composable
internal fun ProjectsScreen(
    papersJson: String?,
    activeName: String?,
    onActivate: (LoadedProject) -> Unit,
    onDeleted: (String) -> Unit,
    onQuickStart: () -> Unit,
    footer: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val dir = remember(context.filesDir) { ProjectStore.dir(context.filesDir) }
    var reload by remember { mutableIntStateOf(0) }
    val entries by produceState<List<ProjectEntry>?>(null, reload) {
        value = withContext(Dispatchers.IO) { ProjectStore.list(dir) }
    }
    var newName by remember { mutableStateOf("") }
    var message by remember { mutableStateOf<String?>(null) }
    var pendingDelete by remember { mutableStateOf<String?>(null) }

    fun reasonText(t: Throwable): String =
        if ((t as? ProjectException)?.reason == ProjectStore.NOT_FOUND) {
            context.getString(R.string.projects_not_found)
        } else {
            context.getString(R.string.projects_failed, t.message ?: t::class.java.simpleName)
        }

    fun save() {
        val json = papersJson ?: return
        val name = newName.ifBlank { activeName ?: "project" }
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { ProjectStore.save(dir, name, json) } }
            result.onSuccess { file ->
                val stem = file.nameWithoutExtension
                onActivate(LoadedProject(stem, json))
                newName = ""
                message = context.getString(R.string.projects_saved, file.name)
            }.onFailure { message = reasonText(it) }
            reload++
        }
    }

    fun open(entry: ProjectEntry) {
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { ProjectStore.load(entry.file) } }
            result.onSuccess { project ->
                onActivate(project)
                message = context.getString(R.string.projects_opened, project.name)
            }.onFailure { message = reasonText(it) }
            reload++
        }
    }

    fun duplicate(entry: ProjectEntry) {
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { ProjectStore.duplicate(dir, entry.file) } }
            result.onSuccess { copy ->
                message = context.getString(R.string.projects_duplicated, copy.nameWithoutExtension)
            }.onFailure { message = reasonText(it) }
            reload++
        }
    }

    fun delete(entry: ProjectEntry) {
        if (pendingDelete != entry.stem) {
            pendingDelete = entry.stem
            return
        }
        pendingDelete = null
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { ProjectStore.delete(entry.file) } }
            result.onSuccess {
                onDeleted(entry.stem)
                message = context.getString(R.string.projects_deleted, entry.stem)
            }.onFailure { message = reasonText(it) }
            reload++
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Text(
            text = stringResource(R.string.projects_title),
            style = MaterialTheme.typography.headlineSmall,
        )
        Text(
            text = if (activeName != null) {
                stringResource(R.string.projects_active, activeName)
            } else {
                stringResource(R.string.projects_none_active)
            },
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(top = 4.dp),
        )
        LazyColumn(modifier = Modifier.fillMaxSize()) {
            item {
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    label = { Text(stringResource(R.string.projects_name)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
                )
                Row(
                    modifier = Modifier.padding(top = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(enabled = papersJson != null, onClick = { save() }) {
                        Text(stringResource(R.string.projects_save_current))
                    }
                    OutlinedButton(onClick = onQuickStart) {
                        Text(stringResource(R.string.projects_quick_start))
                    }
                    OutlinedButton(onClick = { reload++ }) {
                        Text(stringResource(R.string.projects_refresh))
                    }
                }
                if (papersJson == null) {
                    Text(
                        text = stringResource(R.string.projects_need_papers),
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
                message?.let {
                    Text(
                        text = it,
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                }
            }
            val list = entries
            if (list == null) {
                item { Text(text = stringResource(R.string.projects_loading)) }
            } else if (list.isEmpty()) {
                item {
                    Text(
                        text = stringResource(R.string.projects_empty),
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.padding(top = 16.dp),
                    )
                }
            } else {
                items(list, key = { it.stem }) { entry ->
                    Column(modifier = Modifier.fillMaxWidth().padding(top = 12.dp)) {
                        Text(
                            text = entry.stem,
                            style = MaterialTheme.typography.titleSmall,
                        )
                        Row(
                            modifier = Modifier.padding(top = 4.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Button(onClick = { open(entry) }) {
                                Text(stringResource(R.string.projects_open))
                            }
                            OutlinedButton(onClick = { duplicate(entry) }) {
                                Text(stringResource(R.string.projects_duplicate))
                            }
                            OutlinedButton(onClick = { delete(entry) }) {
                                Text(
                                    if (pendingDelete == entry.stem) {
                                        stringResource(R.string.projects_confirm_delete)
                                    } else {
                                        stringResource(R.string.projects_delete)
                                    },
                                )
                            }
                        }
                    }
                }
            }
            item {
                footer()
            }
        }
    }
}
