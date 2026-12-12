package es.egtrans.app

import es.egtrans.app.ui.common.showTabLabels
import androidx.compose.ui.platform.LocalDensity
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AltRoute
import androidx.compose.material.icons.filled.Place
import androidx.compose.material.icons.filled.Route
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Train
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.chrisbanes.haze.hazeSource
import dev.chrisbanes.haze.rememberHazeState
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import es.egtrans.app.ui.common.AutoSyncBanner
import es.egtrans.app.ui.lines.LineScreen
import es.egtrans.app.ui.lines.LinesScreen
import es.egtrans.app.ui.planner.PlannerScreen
import es.egtrans.app.ui.planner.PlannerViewModel
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import es.egtrans.app.ui.live.LiveScreen
import es.egtrans.app.ui.settings.AppearanceScreen
import es.egtrans.app.ui.settings.DataScreen
import es.egtrans.app.ui.settings.LicensesScreen
import es.egtrans.app.ui.stops.StopScreen
import es.egtrans.app.ui.stops.StopsScreen
import androidx.activity.SystemBarStyle
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.DisposableEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.material3.MaterialTheme
import es.egtrans.app.ui.theme.AuroraBackground
import kotlinx.coroutines.runBlocking
import es.egtrans.app.ui.theme.ThemeMode
import es.egtrans.app.ui.theme.EgTransTheme
import es.egtrans.app.ui.theme.GlassBox
import es.egtrans.app.ui.theme.LocalHazeState
import es.egtrans.app.ui.trip.TripScreen

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val app = application as EgTransApp
        // Se lee antes del primer fotograma para no mostrar un instante el tema por defecto.
        val initial = runBlocking { app.settings.initialAppearance() }
        setContent {
            val settings by app.settings.appearance.collectAsStateWithLifecycle(initialValue = initial)
            val dark = when (settings.mode) {
                ThemeMode.DARK -> true
                ThemeMode.LIGHT -> false
                ThemeMode.SYSTEM -> isSystemInDarkTheme()
            }
            // Iconos de la barra de estado y de navegación legibles sobre el fondo elegido.
            DisposableEffect(dark) {
                val transparent = android.graphics.Color.TRANSPARENT
                val style = if (dark) SystemBarStyle.dark(transparent) else SystemBarStyle.light(transparent, transparent)
                enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
                onDispose {}
            }
            EgTransTheme(settings, dark) { AppRoot(app) }
        }
    }
}

private data class Tab(val route: String, val label: String, val icon: androidx.compose.ui.graphics.vector.ImageVector)

private val tabs = listOf(
    Tab("live", "En directo", Icons.Filled.Train),
    Tab("lines", "Líneas", Icons.Filled.Route),
    Tab("planner", "Planificador", Icons.Filled.AltRoute),
    Tab("stops", "Paradas", Icons.Filled.Place),
    Tab("data", "Datos", Icons.Filled.Settings),
)

object Routes {
    fun stop(feed: String, stop: String) = "stop/${Uri.encode(feed)}/${Uri.encode(stop)}"
    fun line(feed: String, line: String) = "line/${Uri.encode(feed)}/${Uri.encode(line)}"
    fun trip(feed: String, trip: String, serviceDate: Long? = null) =
        "trip/${Uri.encode(feed)}/${Uri.encode(trip)}?date=${serviceDate ?: 0}"
}

@Composable
private fun AppRoot(app: EgTransApp) {
    val nav = rememberNavController()
    val entry by nav.currentBackStackEntryAsState()
    val current = entry?.destination?.route
    val haze = rememberHazeState()
    Box(Modifier.fillMaxSize()) {
    AuroraBackground(Modifier.fillMaxSize().hazeSource(haze))
    CompositionLocalProvider(LocalHazeState provides haze) {
    Scaffold(
        containerColor = Color.Transparent,
        contentColor = MaterialTheme.colorScheme.onSurface,
        bottomBar = {
            if (tabs.any { it.route == current }) {
                // Barra de pestañas flotante de cristal.
                // Poco margen lateral: con cinco pestañas, «En directo» y «Planificador» caben en una línea.
                GlassBox(Modifier.navigationBarsPadding().padding(horizontal = 8.dp, vertical = 10.dp)) {
                val labels = showTabLabels(LocalDensity.current.fontScale)
                NavigationBar(containerColor = Color.Transparent, tonalElevation = 0.dp, windowInsets = WindowInsets(0, 0, 0, 0)) {
                    tabs.forEach { t ->
                        NavigationBarItem(
                            selected = current == t.route,
                            onClick = {
                                nav.navigate(t.route) {
                                    popUpTo(nav.graph.findStartDestination().id) { saveState = true }
                                    launchSingleTop = true
                                    restoreState = true
                                }
                            },
                            icon = { Icon(t.icon, contentDescription = if (labels) null else t.label) },
                            alwaysShowLabel = labels,
                            label = if (!labels) null else { {
                                Text(
                                    t.label,
                                    style = MaterialTheme.typography.labelSmall,
                                    maxLines = 1,
                                    softWrap = false,
                                    overflow = TextOverflow.Visible,
                                )
                            } },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = MaterialTheme.colorScheme.onSurface,
                                selectedTextColor = MaterialTheme.colorScheme.primary,
                                indicatorColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.45f),
                                unselectedIconColor = MaterialTheme.colorScheme.onSurfaceVariant,
                                unselectedTextColor = MaterialTheme.colorScheme.onSurfaceVariant,
                            ),
                        )
                    }
                }
                }
            }
        },
    ) { pad ->
        Column(Modifier.padding(pad)) {
        AutoSyncBanner(app, visible = tabs.any { it.route == current })
        NavHost(nav, startDestination = "live", modifier = Modifier.weight(1f)) {
            composable("live") {
                LiveScreen(app.repository, onOpenTrip = { feed, trip -> nav.navigate(Routes.trip(feed, trip)) }, onGoToData = { nav.navigate("data") })
            }
            composable("lines") {
                LinesScreen(app.repository, onOpenLine = { f, l -> nav.navigate(Routes.line(f, l)) }, onGoToData = { nav.navigate("data") })
            }
            composable(
                "line/{feed}/{line}",
                arguments = listOf(navArgument("feed") { type = NavType.StringType }, navArgument("line") { type = NavType.StringType }),
            ) { e ->
                LineScreen(
                    app.repository,
                    feedId = e.arguments?.getString("feed").orEmpty(),
                    lineId = e.arguments?.getString("line").orEmpty(),
                    onBack = { nav.popBackStack() },
                    onOpenStop = { f, s -> nav.navigate(Routes.stop(f, s)) },
                )
            }
            composable("planner") {
                // El estado vive con la entrada de la pestaña: se conserva al abrir una parada y volver.
                val vm: PlannerViewModel = viewModel(factory = viewModelFactory { initializer { PlannerViewModel(app.repository, app.settings) } })
                PlannerScreen(vm, onOpenStop = { f, s -> nav.navigate(Routes.stop(f, s)) }, onGoToData = { nav.navigate("data") })
            }
            composable("stops") {
                StopsScreen(app.repository, app.settings, onOpenStop = { f, s -> nav.navigate(Routes.stop(f, s)) }, onGoToData = { nav.navigate("data") })
            }
            composable("data") { DataScreen(app.repository, app.settings, onOpenLicenses = { nav.navigate("licenses") }, onOpenAppearance = { nav.navigate("appearance") }) }
            composable("appearance") { AppearanceScreen(app.settings, onBack = { nav.popBackStack() }) }
            composable("licenses") { LicensesScreen(onBack = { nav.popBackStack() }) }
            composable(
                "stop/{feed}/{stop}",
                arguments = listOf(navArgument("feed") { type = NavType.StringType }, navArgument("stop") { type = NavType.StringType }),
            ) { e ->
                StopScreen(
                    app.repository,
                    app.settings,
                    feedId = e.arguments?.getString("feed").orEmpty(),
                    stopId = e.arguments?.getString("stop").orEmpty(),
                    onBack = { nav.popBackStack() },
                    onOpenTrip = { feed, trip, date -> nav.navigate(Routes.trip(feed, trip, date)) },
                )
            }
            composable(
                "trip/{feed}/{trip}?date={date}",
                arguments = listOf(
                    navArgument("feed") { type = NavType.StringType },
                    navArgument("trip") { type = NavType.StringType },
                    navArgument("date") { type = NavType.LongType; defaultValue = 0L },
                ),
            ) { e ->
                TripScreen(
                    app.repository,
                    feedId = e.arguments?.getString("feed").orEmpty(),
                    tripId = e.arguments?.getString("trip").orEmpty(),
                    serviceDate = e.arguments?.getLong("date")?.takeIf { it > 0 },
                    onBack = { nav.popBackStack() },
                    onOpenStop = { f, s -> nav.navigate(Routes.stop(f, s)) },
                )
            }
        }
        }
    }
    }
    }
}
