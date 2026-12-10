package es.egtrans.app

import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Place
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Train
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import es.egtrans.app.ui.live.LiveScreen
import es.egtrans.app.ui.settings.DataScreen
import es.egtrans.app.ui.settings.LicensesScreen
import es.egtrans.app.ui.stops.StopScreen
import es.egtrans.app.ui.stops.StopsScreen
import es.egtrans.app.ui.theme.EgTransTheme
import es.egtrans.app.ui.trip.TripScreen

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val app = application as EgTransApp
        setContent { EgTransTheme { AppRoot(app) } }
    }
}

private data class Tab(val route: String, val label: String, val icon: androidx.compose.ui.graphics.vector.ImageVector)

private val tabs = listOf(
    Tab("live", "En directo", Icons.Filled.Train),
    Tab("stops", "Paradas", Icons.Filled.Place),
    Tab("data", "Datos", Icons.Filled.Settings),
)

object Routes {
    fun stop(feed: String, stop: String) = "stop/${Uri.encode(feed)}/${Uri.encode(stop)}"
    fun trip(feed: String, trip: String, serviceDate: Long? = null) =
        "trip/${Uri.encode(feed)}/${Uri.encode(trip)}?date=${serviceDate ?: 0}"
}

@Composable
private fun AppRoot(app: EgTransApp) {
    val nav = rememberNavController()
    val entry by nav.currentBackStackEntryAsState()
    val current = entry?.destination?.route
    Scaffold(
        bottomBar = {
            if (tabs.any { it.route == current }) {
                NavigationBar {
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
                            icon = { Icon(t.icon, contentDescription = null) },
                            label = { Text(t.label) },
                        )
                    }
                }
            }
        },
    ) { pad ->
        NavHost(nav, startDestination = "live", modifier = Modifier.padding(pad)) {
            composable("live") {
                LiveScreen(app.repository, onOpenTrip = { feed, trip -> nav.navigate(Routes.trip(feed, trip)) }, onGoToData = { nav.navigate("data") })
            }
            composable("stops") {
                StopsScreen(app.repository, app.settings, onOpenStop = { f, s -> nav.navigate(Routes.stop(f, s)) }, onGoToData = { nav.navigate("data") })
            }
            composable("data") { DataScreen(app.repository, app.settings, onOpenLicenses = { nav.navigate("licenses") }) }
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
