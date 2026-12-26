package io.biblionexa.android

import androidx.compose.foundation.Canvas
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.gestures.detectTapGestures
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
import androidx.compose.ui.graphics.drawscope.Stroke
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

/** Radius sentuh (px) untuk memilih node. */
private const val TAP_RADIUS_PX = 40f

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
    /** Id dan label node menurut urutan indeks graf (A-03: ego dan jalur). */
    val nodeIds: List<String>,
    val labels: List<String>,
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
    val nodeIds = ArrayList<String>(nodes.length())
    val labels = ArrayList<String>(nodes.length())
    for (i in 0 until nodes.length()) {
        val node = nodes.getJSONObject(i)
        val id = node.getString("id")
        index[id] = i
        nodeIds.add(id)
        labels.add(node.optString("label", id))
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
        nodeIds = nodeIds,
        labels = labels,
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

/** Proyeksi node ke piksel layar (dipakai gambar dan uji ketuk). */
private fun projectNode(d: ExploreGraph, i: Int, w: Float, h: Float, scale: Float, offset: Offset): Offset {
    val worldW = (d.maxX - d.minX).coerceAtLeast(1e-6f)
    val worldH = (d.maxY - d.minY).coerceAtLeast(1e-6f)
    val fit = minOf(w / worldW, h / worldH) * 0.9f * scale
    val cx = (d.minX + d.maxX) / 2f
    val cy = (d.minY + d.maxY) / 2f
    return Offset(
        w / 2f + (d.xs[i] - cx) * fit + offset.x,
        h / 2f + (d.ys[i] - cy) * fit + offset.y,
    )
}

/** Node terdekat dalam radius sentuh, atau -1. */
private fun nearestNode(d: ExploreGraph, w: Float, h: Float, scale: Float, offset: Offset, tap: Offset): Int {
    var best = -1
    var bestDist = TAP_RADIUS_PX
    for (i in d.xs.indices) {
        val p = projectNode(d, i, w, h, scale, offset)
        val dist = (p - tap).getDistance()
        if (dist <= bestDist) {
            bestDist = dist
            best = i
        }
    }
    return best
}

/** Ego network (1–3 lompatan) sebagai penanda node; mengembalikan jumlah node. */
private fun egoHighlight(d: ExploreGraph, seed: Int, hops: Int): Pair<BooleanArray, Int> {
    val doc = JSONObject(FfiEngine(4u).egoNetworkJson(d.graphJson, d.nodeIds[seed], hops.toUInt()))
    val nodes = doc.getJSONArray("nodes")
    val mark = BooleanArray(d.xs.size)
    for (i in 0 until nodes.length()) {
        mark[nodes.getJSONObject(i).getInt("index")] = true
    }
    return mark to nodes.length()
}

/** Jalur terpendek (hop) sebagai penanda; null bila tidak terhubung. */
private fun pathHighlight(d: ExploreGraph, src: Int, dst: Int): Pair<BooleanArray, Int>? {
    val doc = JSONObject(FfiEngine(4u).shortestPathJson(d.graphJson, d.nodeIds[src], d.nodeIds[dst], false))
    if (!doc.getBoolean("reachable")) return null
    val path = doc.getJSONArray("path")
    val mark = BooleanArray(d.xs.size)
    for (i in 0 until path.length()) {
        mark[path.getInt(i)] = true
    }
    return mark to doc.optInt("hops", path.length() - 1)
}

/** Layar Explore (A-03): graf kata kunci, pinch-zoom, seleksi node, ego, dan jalur. */
@Composable
private fun ExploreContent(d: ExploreGraph) {
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    val nodeCount = d.xs.size
    val edgeCount = d.edges.size / 2
    var dpiIndex by remember { mutableIntStateOf(1) }
    var exportMsg by remember { mutableStateOf<String?>(null) }
    var selected by remember { mutableIntStateOf(-1) }
    var pathStart by remember { mutableIntStateOf(-1) }
    var egoHops by remember { mutableIntStateOf(1) }
    var highlight by remember { mutableStateOf<BooleanArray?>(null) }
    var analysisMsg by remember { mutableStateOf<String?>(null) }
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

        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf(1, 2, 3).forEach { h ->
                FilterChip(
                    selected = egoHops == h,
                    onClick = { egoHops = h },
                    label = { Text(stringResource(R.string.explore_hops, h)) },
                )
            }
        }
        Row(
            modifier = Modifier.padding(vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                enabled = selected >= 0,
                onClick = {
                    val seed = selected
                    val hops = egoHops
                    scope.launch {
                        analysisMsg = try {
                            val (mark, count) = withContext(Dispatchers.Default) { egoHighlight(d, seed, hops) }
                            highlight = mark
                            context.getString(R.string.explore_ego_done, count)
                        } catch (t: Throwable) {
                            context.getString(R.string.explore_analysis_failed, t.message ?: t::class.java.simpleName)
                        }
                    }
                },
            ) { Text(stringResource(R.string.explore_ego)) }
            Button(
                enabled = selected >= 0,
                onClick = {
                    pathStart = selected
                    analysisMsg = context.getString(R.string.explore_path_start_set, d.labels[selected])
                },
            ) { Text(stringResource(R.string.explore_set_start)) }
            Button(
                enabled = selected >= 0 && pathStart >= 0,
                onClick = {
                    val src = pathStart
                    val dst = selected
                    scope.launch {
                        analysisMsg = try {
                            val result = withContext(Dispatchers.Default) { pathHighlight(d, src, dst) }
                            if (result == null) {
                                context.getString(R.string.explore_path_none)
                            } else {
                                highlight = result.first
                                context.getString(R.string.explore_path_done, result.second)
                            }
                        } catch (t: Throwable) {
                            context.getString(R.string.explore_analysis_failed, t.message ?: t::class.java.simpleName)
                        }
                    }
                },
            ) { Text(stringResource(R.string.explore_path_to)) }
            Button(onClick = {
                highlight = null
                pathStart = -1
                analysisMsg = null
            }) { Text(stringResource(R.string.explore_clear)) }
        }
        analysisMsg?.let { Text(text = it, style = MaterialTheme.typography.bodySmall) }

        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .pointerInput(Unit) {
                    detectTransformGestures { _, pan, zoom, _ ->
                        scale = (scale * zoom).coerceIn(0.2f, 20f)
                        offset = Offset(offset.x + pan.x, offset.y + pan.y)
                    }
                }
                .pointerInput(Unit) {
                    detectTapGestures { tap ->
                        val hit = nearestNode(
                            d,
                            size.width.toFloat(),
                            size.height.toFloat(),
                            scale,
                            offset,
                            tap,
                        )
                        if (hit >= 0) selected = hit
                    }
                },
        ) {
            val w = size.width
            val h = size.height
            val mark = highlight
            val edgeColor = Color.Gray.copy(alpha = 0.35f)
            var e = 0
            while (e + 1 < d.edges.size) {
                val a = d.edges[e]
                val b = d.edges[e + 1]
                val lit = mark == null || (mark[a] && mark[b])
                drawLine(
                    color = if (lit) edgeColor else edgeColor.copy(alpha = 0.05f),
                    start = projectNode(d, a, w, h, scale, offset),
                    end = projectNode(d, b, w, h, scale, offset),
                    strokeWidth = 1f,
                )
                e += 2
            }

            val radius = 4.dp.toPx()
            for (i in 0 until nodeCount) {
                val c = d.clusters[i]
                val base = OKABE_ITO[((c % OKABE_ITO.size) + OKABE_ITO.size) % OKABE_ITO.size]
                val lit = mark == null || mark[i]
                val center = projectNode(d, i, w, h, scale, offset)
                drawCircle(
                    color = if (lit) base else base.copy(alpha = 0.15f),
                    radius = radius,
                    center = center,
                )
                if (i == selected) {
                    drawCircle(
                        color = Color.Black,
                        radius = radius * 2.2f,
                        center = center,
                        style = Stroke(width = 2.dp.toPx()),
                    )
                }
            }
        }

        if (selected >= 0) {
            Text(
                text = stringResource(R.string.explore_detail, d.labels[selected], d.clusters[selected]),
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(top = 4.dp),
            )
        } else {
            Text(
                text = stringResource(R.string.explore_select_hint),
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
    }
}
