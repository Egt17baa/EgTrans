package es.egtrans.app.ui.common

import android.annotation.SuppressLint
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.style.expressions.Expression
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.LineLayer
import org.maplibre.android.style.layers.Property
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.layers.SymbolLayer
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.Feature
import org.maplibre.geojson.FeatureCollection
import org.maplibre.geojson.LineString
import org.maplibre.geojson.Point

/** Estilo vectorial gratuito y sin clave (OpenFreeMap, datos © OpenStreetMap). */
private const val STYLE_URL = "https://tiles.openfreemap.org/styles/liberty"
private const val SRC_POINTS = "egt-points"
private const val SRC_LINE = "egt-line"
private const val LAYER_CIRCLES = "egt-circles"

data class MapPoint(
    val id: String,
    val lat: Double,
    val lon: Double,
    val color: String?,
    val label: String,
    /** Los puntos destacados (vehículos) se dibujan más grandes. */
    val emphasized: Boolean = true,
)

/** Color de la línea en formato «#RRGGBB», oscurecido si no se vería sobre el mapa claro. */
private fun normalizedColor(c: String?): String {
    val rgb = c?.trim()?.removePrefix("#")?.takeIf { it.length == 6 }?.toIntOrNull(16) ?: 0x8A1538
    val shown = es.egtrans.app.ui.theme.ColorMath.onMap(0xFF000000.toInt() or rgb)
    return "#%06X".format(shown and 0xFFFFFF)
}

private fun points(ps: List<MapPoint>): FeatureCollection = FeatureCollection.fromFeatures(
    ps.map { p ->
        Feature.fromGeometry(Point.fromLngLat(p.lon, p.lat)).apply {
            addStringProperty("id", p.id)
            addStringProperty("color", normalizedColor(p.color))
            addStringProperty("label", p.label)
            addBooleanProperty("big", p.emphasized)
        }
    },
)

/**
 * Mapa MapLibre con puntos (trenes, paradas) y una polilínea opcional.
 * `fitTo` ajusta la cámara a esos puntos la primera vez.
 */
@Composable
// Ver keepGestures: el listener de toques no consume el evento.
@SuppressLint("ClickableViewAccessibility")
fun RailMap(
    points: List<MapPoint>,
    modifier: Modifier = Modifier,
    path: List<Pair<Double, Double>> = emptyList(),
    pathColor: String? = null,
    fitTo: List<Pair<Double, Double>> = emptyList(),
    onPointClick: (String) -> Unit = {},
    /** Sin gestos de mover ni de zoom: dentro de una lista que se desplaza. */
    fixed: Boolean = false,
    description: String = "Mapa",
) {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val mapView = remember { MapView(context).apply { onCreate(null) } }
    var map by remember { mutableStateOf<MapLibreMap?>(null) }
    // Se vuelve a encuadrar cuando cambia lo que hay que enseñar (p. ej. otra búsqueda).
    var fitted by remember(fitTo) { mutableStateOf(false) }
    val click by rememberUpdatedState(onPointClick)

    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, e ->
            when (e) {
                Lifecycle.Event.ON_START -> mapView.onStart()
                Lifecycle.Event.ON_RESUME -> mapView.onResume()
                Lifecycle.Event.ON_PAUSE -> mapView.onPause()
                Lifecycle.Event.ON_STOP -> mapView.onStop()
                else -> Unit
            }
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            mapView.onPause()
            mapView.onStop()
            mapView.onDestroy()
        }
    }

    AndroidView(
        modifier = modifier.semantics { contentDescription = description },
        factory = {
            mapView.getMapAsync { m ->
                m.cameraPosition = CameraPosition.Builder().target(LatLng(40.2, -3.7)).zoom(5.0).build()
                m.uiSettings.isRotateGesturesEnabled = false
                if (fixed) m.uiSettings.setAllGesturesEnabled(false)
                m.setStyle(STYLE_URL) { style ->
                    style.addSource(GeoJsonSource(SRC_LINE))
                    style.addSource(GeoJsonSource(SRC_POINTS))
                    // Borde blanco debajo para que la línea destaque sobre calles y zonas verdes.
                    style.addLayer(
                        LineLayer("egt-path-casing", SRC_LINE).withProperties(
                            PropertyFactory.lineColor("#FFFFFF"),
                            PropertyFactory.lineWidth(8f),
                            PropertyFactory.lineOpacity(0.9f),
                            PropertyFactory.lineCap(Property.LINE_CAP_ROUND),
                            PropertyFactory.lineJoin(Property.LINE_JOIN_ROUND),
                        ),
                    )
                    style.addLayer(
                        LineLayer("egt-path", SRC_LINE).withProperties(
                            PropertyFactory.lineColor(Expression.toColor(Expression.get("color"))),
                            PropertyFactory.lineWidth(5f),
                            PropertyFactory.lineCap(Property.LINE_CAP_ROUND),
                            PropertyFactory.lineJoin(Property.LINE_JOIN_ROUND),
                        ),
                    )
                    style.addLayer(
                        CircleLayer(LAYER_CIRCLES, SRC_POINTS).withProperties(
                            PropertyFactory.circleColor(Expression.toColor(Expression.get("color"))),
                            PropertyFactory.circleRadius(
                                Expression.switchCase(Expression.get("big"), Expression.literal(7f), Expression.literal(4f)),
                            ),
                            PropertyFactory.circleStrokeColor("#FFFFFF"),
                            PropertyFactory.circleStrokeWidth(1.5f),
                        ),
                    )
                    style.addLayer(
                        SymbolLayer("egt-labels", SRC_POINTS).withProperties(
                            PropertyFactory.textField(Expression.get("label")),
                            PropertyFactory.textSize(11f),
                            PropertyFactory.textOffset(arrayOf(0f, 1.3f)),
                            PropertyFactory.textHaloColor("#FFFFFF"),
                            PropertyFactory.textHaloWidth(1.5f),
                            PropertyFactory.textOptional(true),
                        ),
                    )
                    map = m
                }
                m.addOnMapClickListener { latLng ->
                    val hit = m.queryRenderedFeatures(m.projection.toScreenLocation(latLng), LAYER_CIRCLES).firstOrNull()
                    hit?.getStringProperty("id")?.let { click(it); true } ?: false
                }
            }
            // Dentro de una lista, el mapa se queda los gestos que empiezan en él
            // (arrastrar, pellizcar) en vez de cedérselos al desplazamiento de la lista.
            // El listener no consume el evento (devuelve false): MapView sigue recibiendo
            // el toque y gestiona sus clics y su accesibilidad.
            val keepGestures = android.view.View.OnTouchListener { v, e ->
                when (e.actionMasked) {
                    android.view.MotionEvent.ACTION_DOWN -> v.parent?.requestDisallowInterceptTouchEvent(true)
                    android.view.MotionEvent.ACTION_UP, android.view.MotionEvent.ACTION_CANCEL ->
                        v.parent?.requestDisallowInterceptTouchEvent(false)
                }
                false
            }
            mapView.setOnTouchListener(keepGestures)
            mapView
        },
    )

    LaunchedEffect(map, points, path) {
        val m = map ?: return@LaunchedEffect
        val style = m.style ?: return@LaunchedEffect
        style.getSourceAs<GeoJsonSource>(SRC_POINTS)?.setGeoJson(points(points))
        val line = if (path.size >= 2) {
            val f = Feature.fromGeometry(LineString.fromLngLats(path.map { Point.fromLngLat(it.second, it.first) }))
            f.addStringProperty("color", normalizedColor(pathColor))
            FeatureCollection.fromFeature(f)
        } else {
            FeatureCollection.fromFeatures(emptyList())
        }
        style.getSourceAs<GeoJsonSource>(SRC_LINE)?.setGeoJson(line)
        if (!fitted && fitTo.isNotEmpty()) {
            fitted = true
            if (singleSpot(fitTo)) {
                m.moveCamera(CameraUpdateFactory.newLatLngZoom(LatLng(fitTo[0].first, fitTo[0].second), 13.0))
            } else {
                val b = LatLngBounds.Builder().apply { fitTo.forEach { include(LatLng(it.first, it.second)) } }.build()
                m.moveCamera(CameraUpdateFactory.newLatLngBounds(b, 80))
            }
        }
    }
}
