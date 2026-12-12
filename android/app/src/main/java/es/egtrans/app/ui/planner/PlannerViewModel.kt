package es.egtrans.app.ui.planner

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import es.egtrans.app.data.RecentTrip
import es.egtrans.app.data.Repository
import es.egtrans.app.data.SettingsStore
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.nowEpoch
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.egtrans_core.CoreException
import uniffi.egtrans_core.Journey
import uniffi.egtrans_core.PlaceHit
import uniffi.egtrans_core.PlaceRef
import uniffi.egtrans_core.PlaceStop
import uniffi.egtrans_core.PlanNetwork
import uniffi.egtrans_core.plannerFeedIds

/** Redes que usa el planificador con [network] (salen del catálogo del núcleo). */
fun plannerFeeds(network: PlanNetwork): Set<String> = plannerFeedIds(network).toSet()

enum class Field { ORIGIN, DESTINATION }

/** Un lugar elegido: nombre para mostrar y estaciones. */
data class PlaceChoice(val name: String, val place: PlaceRef, val lat: Double?, val lon: Double?)

data class PlannerUiState(
    val originText: String = "",
    val destText: String = "",
    val origin: PlaceChoice? = null,
    val destination: PlaceChoice? = null,
    /** Campo en el que se está escribiendo y sus resultados. */
    val editing: Field? = null,
    val hits: List<PlaceHit> = emptyList(),
    val searching: Boolean = false,
    /** null = ahora. */
    val timeEpoch: Long? = null,
    val arriveBy: Boolean = false,
    /** Redes del cálculo: todas, solo Cercanías o solo metros. */
    val network: PlanNetwork = PlanNetwork.ALL,
    val loading: Boolean = false,
    val journeys: List<Journey> = emptyList(),
    val notices: List<String> = emptyList(),
    val error: String? = null,
    /** Trayecto abierto en detalle (índice en [journeys]). */
    val selected: Int? = null,
    val hasNetworks: Boolean = true,
) {
    val canCalculate: Boolean get() = origin != null && destination != null && !loading
}

class PlannerViewModel(private val repo: Repository, private val settings: SettingsStore) : ViewModel() {
    private val _state = MutableStateFlow(PlannerUiState())
    val state: StateFlow<PlannerUiState> = _state.asStateFlow()

    val recentTrips: StateFlow<List<RecentTrip>> =
        settings.recentTrips.catch { emit(emptyList()) }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    private var searchJob: Job? = null
    private var planJob: Job? = null

    init {
        refreshNetworks()
    }

    /** Vuelve a mirar si hay alguna red del planificador descargada (al volver de «Datos»). */
    fun refreshNetworks() {
        viewModelScope.launch {
            val any = runCatching { repo.feeds().any { it.installed && it.id in plannerFeeds(PlanNetwork.ALL) } }.getOrDefault(true)
            _state.update { it.copy(hasNetworks = any) }
        }
    }

    fun onQuery(field: Field, text: String) {
        _state.update {
            when (field) {
                Field.ORIGIN -> it.copy(originText = text, origin = null)
                Field.DESTINATION -> it.copy(destText = text, destination = null)
            }.copy(editing = field, hits = if (text.isBlank()) emptyList() else it.hits)
        }
        searchJob?.cancel()
        if (text.isBlank()) return
        searchJob = viewModelScope.launch {
            delay(250) // espera a que el usuario deje de escribir
            _state.update { it.copy(searching = true) }
            try {
                val hits = repo.searchPlaces(text)
                // El destino se ordena por cercanía al origen elegido, y al revés.
                val other = _state.value.let { if (field == Field.ORIGIN) it.destination else it.origin }
                val sorted = if (other?.lat != null && other.lon != null) {
                    PlannerFormat.sortedByDistance(hits, other.lat, other.lon) { h -> h.lat to h.lon }
                } else {
                    hits
                }
                _state.update { if (it.editing == field) it.copy(hits = sorted, searching = false, error = null) else it.copy(searching = false) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(searching = false, error = e.userMessage()) }
            }
        }
    }

    fun choose(field: Field, hit: PlaceHit) = set(field, PlaceChoice(hit.name, hit.place, hit.lat, hit.lon))

    private fun set(field: Field, choice: PlaceChoice) {
        searchJob?.cancel()
        _state.update {
            when (field) {
                Field.ORIGIN -> it.copy(origin = choice, originText = choice.name)
                Field.DESTINATION -> it.copy(destination = choice, destText = choice.name)
            }.copy(editing = null, hits = emptyList(), searching = false, error = null)
        }
    }

    fun stopEditing() {
        searchJob?.cancel()
        _state.update { it.copy(editing = null, hits = emptyList(), searching = false) }
    }

    fun swap() = _state.update {
        it.copy(origin = it.destination, destination = it.origin, originText = it.destText, destText = it.originText, journeys = emptyList(), notices = emptyList(), selected = null)
    }

    fun setTime(epoch: Long?) = _state.update { it.copy(timeEpoch = epoch) }

    fun setArriveBy(on: Boolean) = _state.update { it.copy(arriveBy = on) }

    /** Cambia las redes del cálculo y, si ya hay resultados, vuelve a calcular. */
    fun setNetwork(network: PlanNetwork) {
        val before = _state.value
        if (before.network == network) return
        _state.update { it.copy(network = network) }
        // También si se está calculando: el cálculo viejo se cancela y no se enseña con la red nueva.
        if (replanOnNetworkChange(before)) calculate()
    }

    /** La estación del planificador más cercana a una posición, como origen. */
    fun useNearby(field: Field, lat: Double, lon: Double) {
        viewModelScope.launch {
            try {
                val stop = repo.nearbyStations(lat, lon, plannerFeeds(_state.value.network)).firstOrNull()
                if (stop == null) {
                    _state.update { it.copy(error = when (_state.value.network) {
                        PlanNetwork.CERCANIAS -> "No hay estaciones de Cercanías cerca."
                        PlanNetwork.METRO -> "No hay estaciones de metro cerca."
                        PlanNetwork.ALL -> "No hay estaciones de tren o metro cerca."
                    }) }
                } else {
                    set(field, PlaceChoice(stop.name, PlaceRef(listOf(PlaceStop(stop.feedId, stop.stopId))), stop.lat, stop.lon))
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(error = e.userMessage()) }
            }
        }
    }

    fun useRecent(t: RecentTrip) {
        set(Field.ORIGIN, PlaceChoice(t.originName, PlaceRef(t.originStops.map { PlaceStop(it.first, it.second) }), null, null))
        set(Field.DESTINATION, PlaceChoice(t.destName, PlaceRef(t.destStops.map { PlaceStop(it.first, it.second) }), null, null))
        calculate()
    }

    fun calculate() {
        val s = _state.value
        val origin = s.origin ?: return
        val destination = s.destination ?: return
        planJob?.cancel()
        _state.update { it.copy(loading = true, error = null, journeys = emptyList(), notices = emptyList(), selected = null, editing = null, hits = emptyList()) }
        planJob = viewModelScope.launch {
            try {
                val js = repo.planJourneys(origin.place, destination.place, s.timeEpoch ?: nowEpoch(), s.arriveBy, s.network)
                _state.update { it.copy(loading = false, journeys = js, notices = js.firstOrNull()?.notices.orEmpty()) }
                runCatching {
                    settings.addRecentTrip(
                        RecentTrip(
                            origin.name,
                            origin.place.stops.map { it.feedId to it.stopId },
                            destination.name,
                            destination.place.stops.map { it.feedId to it.stopId },
                        ),
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(loading = false, error = plannerMessage(e)) }
            }
        }
    }

    fun open(index: Int) = _state.update { it.copy(selected = index.takeIf { i -> i in it.journeys.indices }) }

    fun closeDetail() = _state.update { it.copy(selected = null) }
}

/** Los mensajes del planificador ya están escritos para el usuario: se muestran tal cual. */
fun plannerMessage(e: Throwable): String = when (e) {
    is CoreException.NotFound -> e.msg
    is CoreException.Data -> e.msg
    else -> e.userMessage()
}

/** Al cambiar de red se vuelve a calcular si había resultados, un error o un cálculo en marcha. */
internal fun replanOnNetworkChange(s: PlannerUiState): Boolean = s.loading || s.journeys.isNotEmpty() || s.error != null
