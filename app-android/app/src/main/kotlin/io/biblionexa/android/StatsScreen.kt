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
import org.json.JSONObject
import uniffi.bibsna_ffi.FfiEngine
import java.util.Locale

/** Tahun referensi indeks statistik; tetap (bukan jam sistem) agar hasil reproduksibel (HC-06). */
private const val STATS_CURRENT_YEAR = 2026

private const val NONE = "—"

private data class ZoneRow(val zone: Int, val sources: Int, val articles: Int, val cumulative: Int)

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
 * Layar Stats (A-04): KPI, Bradford, dan eksponen Lotka dari makalah hasil
 * impor. Callon dan Burst belum tersedia di FFI (handoff ui-to-core).
 */
@Composable
internal fun StatsScreen(papersJson: String?) {
    val state by produceState<StatsState>(StatsState.Loading, papersJson) {
        value = if (papersJson == null) {
            StatsState.Empty
        } else {
            withContext(Dispatchers.Default) {
                try {
                    val json = FfiEngine(4u).corpusStatisticsJson(papersJson, STATS_CURRENT_YEAR)
                    StatsState.Ready(parseStats(json))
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
