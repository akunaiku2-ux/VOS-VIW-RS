package io.biblionexa.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import org.json.JSONArray
import org.json.JSONObject
import uniffi.bibsna_ffi.FfiEngine
import java.util.Locale

/** Tahun referensi indeks statistik; tetap (bukan jam sistem) agar hasil reproduksibel (HC-06). */
private const val STATS_CURRENT_YEAR = 2026

private const val NONE = "—"

/** Seed tetap untuk tata letak VOS yang dipakai Callon (HC-06). */
private const val STATS_LAYOUT_SEED = 42UL

/** Parameter Kleinberg untuk Burst (skala s dan gamma), sama dengan default CORE. */
private const val BURST_SCALE = 2.0
private const val BURST_GAMMA = 1.0

/** Hanya kata kunci dengan minimal sejumlah dokumen yang diuji burst. */
private const val BURST_MIN_DOCS = 3
private const val BURST_TOP_TERMS = 10
private const val BURST_ROWS_MAX = 20

/** Batas rentang tahun agar tahun salah ketik tidak membuat deret raksasa. */
private const val BURST_MAX_SPAN = 200
private const val CALLON_TERMS_SHOWN = 6

private data class ZoneRow(val zone: Int, val sources: Int, val articles: Int, val cumulative: Int)

/** Satu tema Callon: kuadran tetap berupa nama varian CORE (Motor, Basic, Niche, EmergingOrDeclining). */
private data class ThemeRow(
    val cluster: Int,
    val quadrant: String,
    val centrality: Double,
    val density: Double,
    val terms: List<String>,
)

/** Satu interval burst kata kunci dari `detect_bursts_json`. */
private data class BurstRow(
    val term: String,
    val start: Int,
    val end: Int,
    val events: Long,
    val weight: Double,
)

private data class StatsData(
    val publications: Int,
    val totalCitations: Long,
    val hIndex: Long,
    val gIndex: Long,
    val mIndex: Double?,
    val firstYear: Int?,
    val lastYear: Int?,
    val yearsActive: Int,
    val authors: Int,
    val sources: Int,
    val coreSources: Int?,
    val multiplier: Double?,
    val zones: List<ZoneRow>,
    val lotkaExponent: Double?,
    val themes: List<ThemeRow> = emptyList(),
    val bursts: List<BurstRow> = emptyList(),
)

private sealed interface StatsState {
    data object Empty : StatsState
    data object Loading : StatsState
    data class Ready(val data: StatsData) : StatsState
    data class Failed(val reason: String) : StatsState
}

private fun JSONObject.optDoubleOrNull(key: String): Double? = if (isNull(key)) null else getDouble(key)

private fun JSONObject.optIntOrNull(key: String): Int? = if (isNull(key)) null else getInt(key)

/** Membaca `corpus_statistics_json` (serde snake_case) menjadi model layar. */
private fun parseStats(json: String): StatsData {
    val doc = JSONObject(json)
    val idx = doc.getJSONObject("indices")
    val bradford = doc.optJSONObject("bradford")
    val lotka = doc.optJSONObject("lotka")
    val zones = bradford?.optJSONArray("zones")?.let { arr ->
        (0 until arr.length()).map { i ->
            val z = arr.getJSONObject(i)
            ZoneRow(
                zone = z.getInt("zone"),
                sources = z.getJSONArray("sources").length(),
                articles = z.getInt("articles"),
                cumulative = z.getInt("cumulative_articles"),
            )
        }
    } ?: emptyList()
    return StatsData(
        publications = idx.getInt("publications"),
        totalCitations = idx.getLong("total_citations"),
        hIndex = idx.getLong("h_index"),
        gIndex = idx.getLong("g_index"),
        mIndex = idx.optDoubleOrNull("m_index"),
        firstYear = idx.optIntOrNull("first_year"),
        lastYear = idx.optIntOrNull("last_year"),
        yearsActive = idx.getInt("years_active"),
        authors = doc.getInt("author_count"),
        sources = doc.getInt("source_count"),
        coreSources = bradford?.getJSONArray("core_sources")?.length(),
        multiplier = bradford?.optDoubleOrNull("multiplier"),
        zones = zones,
        lotkaExponent = lotka?.getDouble("exponent"),
    )
}

/**
 * Tema Callon dari graf kata kunci (`build_network_json` + `analyze_graph_json`
 * + `callon_themes_json`). Kegagalan bagian ini tidak menjatuhkan KPI: hasilnya kosong.
 */
private fun parseCallon(engine: FfiEngine, papersJson: String): List<ThemeRow> = try {
    val built = JSONObject(engine.buildNetworkJsonSync(papersJson, "keyword", "{}"))
    val graphJson = built.getJSONObject("graph").toString()
    val analysis = JSONObject(engine.analyzeGraphJson(graphJson, STATS_LAYOUT_SEED, "vos", false))
    val assignment = analysis.getJSONObject("communities").getJSONArray("assignment").toString()
    val arr = JSONArray(engine.callonThemesJson(graphJson, assignment))
    (0 until arr.length()).map { i ->
        val t = arr.getJSONObject(i)
        val terms = t.getJSONArray("terms")
        ThemeRow(
            cluster = t.getInt("cluster"),
            quadrant = t.getString("quadrant"),
            centrality = t.getDouble("centrality"),
            density = t.getDouble("density"),
            terms = (0 until terms.length()).map { terms.getString(it) },
        )
    }
} catch (e: Exception) {
    emptyList()
}

/**
 * Burst per kata kunci (author + index keywords, huruf kecil) dari jumlah
 * dokumen per tahun publikasi, diuji dengan `detect_bursts_json`.
 */
private fun parseBursts(engine: FfiEngine, papersJson: String): List<BurstRow> = try {
    val papers = JSONArray(papersJson)
    val docsPerTerm = HashMap<String, HashMap<Int, Int>>()
    var minYear = Int.MAX_VALUE
    var maxYear = Int.MIN_VALUE
    for (i in 0 until papers.length()) {
        val p = papers.getJSONObject(i)
        if (p.isNull("publication_year")) continue
        val year = p.getInt("publication_year")
        if (year < minYear) minYear = year
        if (year > maxYear) maxYear = year
        val terms = HashSet<String>()
        for (key in listOf("author_keywords", "index_keywords")) {
            val arr = p.optJSONArray(key) ?: continue
            for (j in 0 until arr.length()) {
                val t = arr.optString(j).trim().lowercase(Locale.ROOT)
                if (t.isNotEmpty()) terms.add(t)
            }
        }
        for (t in terms) {
            val byYear = docsPerTerm.getOrPut(t) { HashMap() }
            byYear[year] = (byYear[year] ?: 0) + 1
        }
    }
    if (docsPerTerm.isEmpty() || minYear >= maxYear || maxYear - minYear > BURST_MAX_SPAN) {
        emptyList()
    } else {
        val years = (minYear..maxYear).toList()
        val yearsJson = JSONArray(years).toString()
        val top = docsPerTerm
            .map { (term, byYear) -> Triple(term, byYear, byYear.values.sum()) }
            .filter { it.third >= BURST_MIN_DOCS }
            .sortedWith(compareByDescending<Triple<String, Map<Int, Int>, Int>> { it.third }.thenBy { it.first })
            .take(BURST_TOP_TERMS)
        val rows = ArrayList<BurstRow>()
        for ((term, byYear, _) in top) {
            val counts = years.map { y -> byYear[y] ?: 0 }
            val arr = JSONArray(engine.detectBurstsJson(yearsJson, JSONArray(counts).toString(), BURST_SCALE, BURST_GAMMA))
            for (k in 0 until arr.length()) {
                val b = arr.getJSONObject(k)
                rows.add(
                    BurstRow(
                        term = term,
                        start = b.getInt("start_year"),
                        end = b.getInt("end_year"),
                        events = b.getLong("total_events"),
                        weight = b.getDouble("weight"),
                    ),
                )
            }
        }
        rows.sortedByDescending { it.weight }.take(BURST_ROWS_MAX)
    }
} catch (e: Exception) {
    emptyList()
}

private fun quadrantRes(q: String): Int = when (q) {
    "Motor" -> R.string.stats_q_motor
    "Basic" -> R.string.stats_q_basic
    "Niche" -> R.string.stats_q_niche
    else -> R.string.stats_q_emerging
}

/**
 * Layar Stats (A-04): KPI, Bradford, eksponen Lotka, tema Callon, dan Burst
 * kata kunci dari makalah hasil impor.
 */
@Composable
internal fun StatsScreen(papersJson: String?) {
    val state by produceState<StatsState>(StatsState.Loading, papersJson) {
        value = if (papersJson == null) {
            StatsState.Empty
        } else {
            withContext(Dispatchers.Default) {
                try {
                    val engine = EngineConfig.engine()
                    val base = parseStats(engine.corpusStatisticsJson(papersJson, STATS_CURRENT_YEAR))
                    StatsState.Ready(
                        base.copy(
                            themes = parseCallon(engine, papersJson),
                            bursts = parseBursts(engine, papersJson),
                        ),
                    )
                } catch (t: Throwable) {
                    StatsState.Failed(t.message ?: t::class.java.simpleName)
                }
            }
        }
    }

    when (val s = state) {
        StatsState.Empty -> Text(
            text = stringResource(R.string.stats_empty),
            modifier = Modifier.padding(24.dp),
        )
        StatsState.Loading -> Text(
            text = stringResource(R.string.stats_loading),
            modifier = Modifier.padding(24.dp),
        )
        is StatsState.Failed -> Text(
            text = stringResource(R.string.stats_failed, s.reason),
            modifier = Modifier.padding(24.dp),
        )
        is StatsState.Ready -> StatsContent(s.data)
    }
}

@Composable
private fun StatsContent(d: StatsData) {
    val cpd = if (d.publications == 0) NONE else
        String.format(Locale.ROOT, "%.2f", d.totalCitations.toDouble() / d.publications)
    val years = if (d.firstYear != null && d.lastYear != null) "${d.firstYear}–${d.lastYear}" else NONE
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Text(text = stringResource(R.string.stats_title), style = MaterialTheme.typography.headlineSmall)
        KpiRow(stringResource(R.string.stats_documents), d.publications.toString())
        KpiRow(stringResource(R.string.stats_authors), d.authors.toString())
        KpiRow(stringResource(R.string.stats_sources), d.sources.toString())
        KpiRow(stringResource(R.string.stats_years), years)
        KpiRow(stringResource(R.string.stats_citations), d.totalCitations.toString())
        KpiRow(stringResource(R.string.stats_cpd), cpd)
        KpiRow("h-index", d.hIndex.toString())
        KpiRow("g-index", d.gIndex.toString())
        KpiRow("m-index", d.mIndex?.let { String.format(Locale.ROOT, "%.2f", it) } ?: NONE)
        KpiRow(stringResource(R.string.stats_years_active), d.yearsActive.toString())

        Text(
            text = stringResource(R.string.stats_bradford),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 16.dp),
        )
        val core = d.coreSources
        if (core == null) {
            Text(text = stringResource(R.string.stats_not_enough))
        } else {
            Text(text = stringResource(R.string.stats_core, core))
            val mult = d.multiplier
            Text(
                text = if (mult == null) {
                    stringResource(R.string.stats_need_zones)
                } else {
                    stringResource(R.string.stats_multiplier, String.format(Locale.ROOT, "%.2f", mult))
                },
            )
            d.zones.forEach { z ->
                Text(
                    text = stringResource(R.string.stats_zone_row, z.zone, z.sources, z.articles, z.cumulative),
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }

        Text(
            text = stringResource(R.string.stats_lotka),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 16.dp),
        )
        val exponent = d.lotkaExponent
        Text(
            text = if (exponent == null) {
                stringResource(R.string.stats_not_enough)
            } else {
                stringResource(R.string.stats_lotka_exponent, String.format(Locale.ROOT, "%.2f", exponent))
            },
        )

        Text(
            text = stringResource(R.string.stats_callon),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 16.dp),
        )
        if (d.themes.isEmpty()) {
            Text(text = stringResource(R.string.stats_not_enough))
        } else {
            d.themes.forEach { t ->
                Text(
                    text = stringResource(
                        R.string.stats_callon_row,
                        t.cluster,
                        stringResource(quadrantRes(t.quadrant)),
                        String.format(Locale.ROOT, "%.2f", t.centrality),
                        String.format(Locale.ROOT, "%.2f", t.density),
                        t.terms.take(CALLON_TERMS_SHOWN).joinToString(", "),
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }

        Text(
            text = stringResource(R.string.stats_burst),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = 16.dp),
        )
        if (d.bursts.isEmpty()) {
            Text(text = stringResource(R.string.stats_not_enough))
        } else {
            d.bursts.forEach { b ->
                Text(
                    text = stringResource(
                        R.string.stats_burst_row,
                        b.term,
                        b.start,
                        b.end,
                        b.events.toInt(),
                        String.format(Locale.ROOT, "%.2f", b.weight),
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
    }
}

@Composable
private fun KpiRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(text = label, style = MaterialTheme.typography.bodyLarge)
        Text(text = value, style = MaterialTheme.typography.bodyLarge)
    }
}
