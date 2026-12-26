package io.biblionexa.android

import android.content.Context
import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.produceState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.util.Locale

/** Lima tab utama (master §6.2). Status engine ditampilkan dari binding FFI (M4). */
private val TABS = listOf(
    R.string.nav_projects,
    R.string.nav_import,
    R.string.nav_map,
    R.string.nav_stats,
    R.string.nav_settings,
)

/** Indeks tab Import di [TABS]. */
private const val IMPORT_TAB = 1

/** Indeks tab Map (Explore, A-03) di [TABS]. */
private const val MAP_TAB = 2

/** Indeks tab Stats di [TABS]. */
private const val STATS_TAB = 3

/** Indeks tab Settings di [TABS]. */
private const val SETTINGS_TAB = 4

/** Indeks tab Projects (A-01) di [TABS]. */
private const val PROJECTS_TAB = 0

/**
 * Preferensi sesi (A-05): tema (0 sistem, 1 terang, 2 gelap), bahasa
 * ("system", "en", "id"), dan jumlah thread engine. Tidak disimpan ke disk.
 */
internal class AppPrefs {
    var themeMode by mutableIntStateOf(0)
    var language by mutableStateOf("system")
    var threads by mutableIntStateOf(4)
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val prefs = remember { AppPrefs() }
            BiblionexaTheme(prefs.themeMode, prefs.language) {
                AppShell(prefs)
            }
        }
    }
}

@Composable
private fun BiblionexaTheme(themeMode: Int, language: String, content: @Composable () -> Unit) {
    val dark = when (themeMode) {
        1 -> false
        2 -> true
        else -> androidx.compose.foundation.isSystemInDarkTheme()
    }
    val scheme = if (dark) darkColorScheme() else lightColorScheme()
    val base = LocalContext.current
    val localized = remember(base, language) { base.withAppLanguage(language) }
    CompositionLocalProvider(LocalContext provides localized) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}

/** Konteks dengan bahasa aplikasi; "system" memakai bahasa perangkat. */
private fun Context.withAppLanguage(tag: String): Context {
    if (tag == "system") return this
    val config = Configuration(resources.configuration)
    config.setLocale(Locale.forLanguageTag(tag))
    return createConfigurationContext(config)
}

@Composable
private fun AppShell(prefs: AppPrefs) {
    var selected by remember { mutableIntStateOf(0) }
    /** Makalah hasil impor (JSON array); dibagikan ke layar Stats. */
    var papersJson by remember { mutableStateOf<String?>(null) }
    /** Nama proyek yang sedang aktif (A-01); null bila belum ada. */
    var activeProject by remember { mutableStateOf<String?>(null) }
    /** Sub-tab Import yang diminta (0 Berkas, 1 OpenAlex); di-reset saat tab diklik. */
    var importSub by remember { mutableIntStateOf(0) }
    // Kunci OpenAlex hanya di memori sesi (ADR-0104): sengaja bukan rememberSaveable.
    var openAlexKey by remember { mutableStateOf("") }
    Scaffold(
        bottomBar = {
            NavigationBar {
                TABS.forEachIndexed { index, labelRes ->
                    NavigationBarItem(
                        selected = selected == index,
                        onClick = {
                            selected = index
                            importSub = 0
                        },
                        icon = { Box(Modifier.padding(4.dp)) { Text("•") } },
                        label = { Text(stringResource(labelRes)) },
                    )
                }
            }
        },
    ) { padding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(24.dp),
            contentAlignment = Alignment.Center,
        ) {
            when (selected) {
                PROJECTS_TAB -> ProjectsScreen(
                    papersJson = papersJson,
                    activeName = activeProject,
                    onActivate = { project ->
                        papersJson = project.papersJson
                        activeProject = project.name
                    },
                    onDeleted = { if (activeProject == it) activeProject = null },
                    onQuickStart = {
                        importSub = 1
                        selected = IMPORT_TAB
                    },
                    footer = { EngineStatus() },
                )
                IMPORT_TAB -> ImportHub(
                    initialSub = importSub,
                    onImported = { papersJson = it },
                    apiKey = openAlexKey,
                    onApiKeyChange = { openAlexKey = it },
                )
                MAP_TAB -> ExploreScreen(papersJson)
                STATS_TAB -> StatsScreen(papersJson)
                SETTINGS_TAB -> SettingsScreen(
                    prefs = prefs,
                    papersJson = papersJson,
                    apiKey = openAlexKey,
                    onApiKeyChange = { openAlexKey = it },
                )
            }
        }
    }
}

/** Hasil pemuatan engine; dihitung di luar main thread (FFI v1 sinkron). */
private sealed interface EngineState {
    data object Loading : EngineState
    data class Ready(val core: String, val contract: String, val sqlite: String, val selfCheck: String?) : EngineState
    data class Failed(val reason: String) : EngineState
}

@Composable
internal fun EngineStatus() {
    val state by produceState<EngineState>(initialValue = EngineState.Loading) {
        value = withContext(Dispatchers.Default) {
            try {
                val engine = EngineConfig.engine()
                val check = runCatching { engine.selfCheckJson() }
                EngineState.Ready(
                    core = engine.coreVersion(),
                    contract = engine.contractVersion(),
                    sqlite = engine.sqliteVersion(),
                    selfCheck = check.exceptionOrNull()?.message,
                )
            } catch (t: Throwable) {
                EngineState.Failed(t.message ?: t::class.java.simpleName)
            }
        }
    }
    val text = when (val s = state) {
        EngineState.Loading -> stringResource(R.string.engine_loading)
        is EngineState.Failed -> stringResource(R.string.engine_failed, s.reason)
        is EngineState.Ready -> buildString {
            append(stringResource(R.string.engine_ready, s.core, s.contract, s.sqlite))
            append("\n")
            append(
                if (s.selfCheck == null) stringResource(R.string.engine_selfcheck_ok)
                else stringResource(R.string.engine_selfcheck_failed, s.selfCheck),
            )
        }
    }
    Text(text = text, style = MaterialTheme.typography.bodyLarge)
}
