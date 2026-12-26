package io.biblionexa.android

import androidx.compose.foundation.Canvas
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import uniffi.bibsna_ffi.FfiEngine

/** Seed tetap agar tata letak reproduksibel (HC-06). */
private const val EXPLORE_SEED = 42UL

/** Resolusi ekspor PNG (sama dengan EXPORT_DPI di core/bridge Windows). */
private val EXPORT_DPI = listOf(150.0, 300.0, 600.0)

/** Palet Okabe-Ito (ramah buta warna, design-system). */
private val OKABE_ITO = listOf(
    Color(0xFF0072B2),
    Color(0xFFE69F00),
    Color(0xFF009E73),
    Color(0xFFD55E00),
    Color(0xFF56B4E9),
    Color(0xFFCC79A7),
    Color(0xFFF0E442),
)

private data class ExploreGraph(
    val xs: FloatArray,
    val ys: FloatArray,
    val clusters: IntArray,
    /** Pasangan indeks (sumber, target) berurutan. */
    val edges: IntArray,
    val minX: Float,
    val maxX: Float,
    val minY: Float,
    val maxY: Float,
    val communities: Int,
    /** Graf, posisi, dan klaster sebagai JSON untuk ekspor PNG (FFI). */
    val graphJson: String,
    val positionsJson: String,
    val clustersJson: String,
)

private sealed interface ExploreState {
    data object Empty : ExploreState
    data object Loading : ExploreState
    data class Ready(val data: ExploreGraph) : ExploreState
    data class Failed(val reason: String) : ExploreState
}

/**
 * Membangun graf kata kunci dari makalah impor lalu menganalisis tata letak
 * VOS (`build_network_json` + `analyze_graph_json`, A-03).
 */
private fun parseExplore(papersJson: String): ExploreGraph {
    val engine = FfiEngine(4u)
    val built = JSONObject(engine.buildNetworkJsonSync(papersJson, "keyword", "{}"))
    val graph = built.getJSONObject("graph")
    val nodes = graph.getJSONArray("nodes")
    val index = HashMap<String, Int>(nodes.length() * 2)
    for (i in 0 until nodes.length()) {
        index[nodes.getJSONObject(i).getString("id")] = i
    }
    val edgeArr = graph.optJSONArray("edges") ?: JSONArray()
    val pairs = ArrayList<Int>(edgeArr.length() * 2)
    for (i in 0 until edgeArr.length()) {
        val e = edgeArr.getJSONObject(i)
        val a = index[e.getString("source")]
        val b = index[e.getString("target")]
        if (a != null && b != null) {
            pairs.add(a)
            pairs.add(b)
        }
    }

    val analysis = JSONObject(engine.analyzeGraphJson(graph.toString(), EXPLORE_SEED, "vos", false))
    val positions = analysis.getJSONObject("layout").getJSONArray("positions")
    val communities = analysis.getJSONObject("communities")
    val assign = communities.getJSONArray("assignment")
    val n = positions.length()
    val xs = FloatArray(n)
    val ys = FloatArray(n)
    val clusters = IntArray(n)
    var minX = Float.MAX_VALUE
    var maxX = -Float.MAX_VALUE
    var minY = Float.MAX_VALUE
    var maxY = -Float.MAX_VALUE
    for (i in 0 until n) {
        val p = positions.getJSONArray(i)
        val x = p.optDouble(0, 0.0).toFloat()
        val y = p.optDouble(1, 0.0).toFloat()
        xs[i] = x
        ys[i] = y
        clusters[i] = assign.optInt(i, 0)
        if (x < minX) minX = x
        if (x > maxX) maxX = x
        if (y < minY) minY = y
        if (y > maxY) maxY = y
    }
    if (n == 0) {
        minX = 0f
        maxX = 0f
        minY = 0f
        maxY = 0f
    }
    return ExploreGraph(
        xs = xs,
        ys = ys,
        clusters = clusters,
        edges = pairs.toIntArray(),
        minX = minX,
        maxX = maxX,
        minY = minY,
        maxY = maxY,
        communities = communities.getInt("count"),
        graphJson = graph.toString(),
        positionsJson = positions.toString(),
        clustersJson = assign.toString(),
    )
}

/** Layar Explore (A-03): graf kata kunci dengan pinch-zoom dan geser. */
@Composable
internal fun ExploreScreen(papersJson: String?) {
    val state by produceState<ExploreState>(ExploreState.Loading, papersJson) {
        value = if (papersJson == null) {
            ExploreState.Empty
        } else {
            withContext(Dispatchers.Default) {
                try {
                    ExploreState.Ready(parseExplore(papersJson))
                } catch (t: Throwable) {
                    ExploreState.Failed(t.message ?: t::class.java.simpleName)
                }
            }
        }
    }

    when (val s = state) {
        ExploreState.Empty -> Text(
            text = stringResource(R.string.explore_empty),
            modifier = Modifier.padding(24.dp),
        )
        ExploreState.Loading -> Text(
            text = stringResource(R.string.explore_loading),
            modifier = Modifier.padding(24.dp),
        )
        is ExploreState.Failed -> Text(
            text = stringResource(R.string.explore_failed, s.reason),
            modifier = Modifier.padding(24.dp),
        )
        is ExploreState.Ready -> ExploreContent(s.data)
    }
}

@Composable
private fun ExploreContent(d: ExploreGraph) {
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    val nodeCount = d.xs.size
    val edgeCount = d.edges.size / 2
    var dpiIndex by remember { mutableIntStateOf(1) }
    var exportMsg by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val savePng = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("image/png"),
    ) { uri ->
        if (uri != null) {
            val dpi = EXPORT_DPI[dpiIndex]
            scope.launch {
                exportMsg = try {
                    withContext(Dispatchers.IO) {
                        val bytes = FfiEngine(4u).renderMapPngDpi(
                            d.graphJson,
                            d.positionsJson,
                            d.clustersJson,
                            dpi,
                        )
                        val out = context.contentResolver.openOutputStream(uri)
                            ?: error("no output stream")
                        out.use { it.write(bytes) }
                    }
                    context.getString(R.string.explore_saved)
                } catch (t: Throwable) {
                    context.getString(R.string.explore_save_failed, t.message ?: t::class.java.simpleName)
                }
            }
        }
    }

    Column(modifier = Modifier.fillMaxSize().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Text(
            text = stringResource(R.string.explore_summary, nodeCount, edgeCount, d.communities),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            text = stringResource(R.string.explore_hint),
            style = MaterialTheme.typography.bodySmall,
        )
        Row(
            modifier = Modifier.padding(vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            EXPORT_DPI.forEachIndexed { i, dpi ->
                FilterChip(
                    selected = dpiIndex == i,
                    onClick = { dpiIndex = i },
                    label = { Text(stringResource(R.string.explore_dpi, dpi.toInt())) },
                )
            }
            Button(onClick = { savePng.launch("biblionexa-explore.png") }) {
                Text(stringResource(R.string.explore_save))
            }
        }
        exportMsg?.let { Text(text = it, style = MaterialTheme.typography.bodySmall) }
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .pointerInput(Unit) {
                    detectTransformGestures { _, pan, zoom, _ ->
                        scale = (scale * zoom).coerceIn(0.2f, 20f)
                        offset = Offset(offset.x + pan.x, offset.y + pan.y)
                    }
                },
        ) {
            val worldW = (d.maxX - d.minX).coerceAtLeast(1e-6f)
            val worldH = (d.maxY - d.minY).coerceAtLeast(1e-6f)
            val fit = minOf(size.width / worldW, size.height / worldH) * 0.9f * scale
            val cx = (d.minX + d.maxX) / 2f
            val cy = (d.minY + d.maxY) / 2f
            val center = Offset(size.width / 2f, size.height / 2f)

            fun screenOf(i: Int): Offset = Offset(
                center.x + (d.xs[i] - cx) * fit + offset.x,
                center.y + (d.ys[i] - cy) * fit + offset.y,
            )

            val edgeColor = Color.Gray.copy(alpha = 0.35f)
            var e = 0
            while (e + 1 < d.edges.size) {
                val a = d.edges[e]
                val b = d.edges[e + 1]
                drawLine(
                    color = edgeColor,
                    start = screenOf(a),
                    end = screenOf(b),
                    strokeWidth = 1f,
                )
                e += 2
            }

            val radius = 4.dp.toPx()
            for (i in 0 until nodeCount) {
                val c = d.clusters[i]
                val color = OKABE_ITO[((c % OKABE_ITO.size) + OKABE_ITO.size) % OKABE_ITO.size]
                drawCircle(color = color, radius = radius, center = screenOf(i))
            }
        }
    }
}
