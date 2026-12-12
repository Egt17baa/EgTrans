package es.egtrans.app.ui.planner

import kotlinx.coroutines.flow.first
import uniffi.egtrans_core.CrtmArrival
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
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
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
    /** Próximos trenes en tiempo real en el origen (CRTM), cuando hay líneas sin horarios. */
    val live: List<CrtmArrival> = emptyList(),
    val liveStation: String? = null,
) {
    /** Basta con escribir los nombres: si no se elige una sugerencia, se busca al calcular. */
    val canCalculate: Boolean get() = (origin != null || originText.isNotBlank()) && (destination != null || destText.isNotBlank()) && !loading

    /** Predicción que se ve dentro del campo mientras se escribe en él. */
    fun predictionFor(field: Field): PlaceHit? =
        if (editing != field) null else PlannerFormat.prediction(if (field == Field.ORIGIN) originText else destText, hits)

    /** Otra red: el planificador se queda limpio (las estaciones elegidas eran de la red anterior). */
    fun withNetwork(n: PlanNetwork): PlannerUiState = PlannerUiState(network = n, hasNetworks = hasNetworks)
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
            val installed = runCatching { repo.feeds().filter { it.installed }.map { it.id }.toSet() }.getOrNull()
            val any = installed?.let { ids -> PlanNetwork.entries.any { n -> ids.any { it in plannerFeeds(n) } } } ?: true
            _state.update { it.copy(hasNetworks = any) }
            // Con solo autobuses descargados, se empieza por «Autobuses» (si el usuario aún no ha elegido nada).
            val pristine = _state.value.let { it.network == PlanNetwork.ALL && it.origin == null && it.destination == null && it.originText.isEmpty() && it.destText.isEmpty() }
            if (installed != null && pristine) {
                val n = PlannerFormat.defaultNetwork(installed, plannerFeeds(PlanNetwork.ALL), plannerFeeds(PlanNetwork.BUS))
                if (n != PlanNetwork.ALL) _state.update { it.withNetwork(n) }
            }
        }
    }

    /** Lo que el usuario cambia a mano manda sobre un cálculo que aún no ha terminado. */
    private fun cancelPlan() {
        if (planJob?.isActive == true) {
            planJob?.cancel()
            _state.update { it.copy(loading = false) }
        }
    }

    fun onQuery(field: Field, text: String) {
        cancelPlan()
        _state.update {
            when (field) {
                Field.ORIGIN -> it.copy(originText = text, origin = null)
                Field.DESTINATION -> it.copy(destText = text, destination = null)
            }.copy(editing = field, hits = if (text.isBlank()) emptyList() else it.hits, searching = text.isNotBlank())
        }
        searchJob?.cancel()
        if (text.isBlank()) return
        searchJob = viewModelScope.launch {
            delay(250) // espera a que el usuario deje de escribir
            try {
                val hits = repo.searchPlaces(text, _state.value.network)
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

    fun swap() {
        cancelPlan()
        _state.update {
            it.copy(origin = it.destination, destination = it.origin, originText = it.destText, destText = it.originText, journeys = emptyList(), notices = emptyList(), selected = null, live = emptyList(), liveStation = null)
        }
    }

    fun setTime(epoch: Long?) = _state.update { it.copy(timeEpoch = epoch) }

    fun setArriveBy(on: Boolean) = _state.update { it.copy(arriveBy = on) }

    /** Cambia las redes del cálculo y deja el planificador limpio para buscar en ellas. */
    fun setNetwork(network: PlanNetwork) {
        if (_state.value.network == network) return
        searchJob?.cancel()
        planJob?.cancel()
        _state.update { it.withNetwork(network) }
    }

    /** La estación del planificador más cercana a una posición, como origen. */
    fun useNearby(field: Field, lat: Double, lon: Double) {
        cancelPlan()
        viewModelScope.launch {
            try {
                val stop = repo.nearbyStations(lat, lon, plannerFeeds(_state.value.network)).firstOrNull()
                if (stop == null) {
                    _state.update { it.copy(error = PlannerFormat.nothingNearby(_state.value.network)) }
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
        if (!s.canCalculate) return
        planJob?.cancel()
        searchJob?.cancel()
        _state.update { it.copy(loading = true, error = null, journeys = emptyList(), notices = emptyList(), selected = null, editing = null, hits = emptyList(), searching = false, live = emptyList(), liveStation = null) }
        planJob = viewModelScope.launch {
            var resolved: PlaceChoice? = s.origin
            try {
                // Lo escrito sin elegir sugerencia se resuelve aquí, con la red elegida.
                val origin = s.origin ?: resolveTyped(Field.ORIGIN, s.originText, s.network) ?: return@launch
                resolved = origin
                val destination = s.destination ?: resolveTyped(Field.DESTINATION, s.destText, s.network) ?: return@launch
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
                if (js.firstOrNull()?.notices.orEmpty().isNotEmpty()) loadLive(origin)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(loading = false, error = plannerMessage(e)) }
                if (e !is CoreException.Network) loadLive(resolved)
            }
        }
    }

    /** Tiempo real del CRTM en el origen: para las líneas que el CRTM publica sin horarios (Metro 3). */
    private suspend fun loadLive(origin: PlaceChoice?) {
        val stops = origin?.let { PlannerFormat.realtimeStops(it.place) }.orEmpty()
        if (stops.isEmpty() || !runCatching { settings.crtmRealtime.first() }.getOrDefault(false)) return
        val arrivals = stops.flatMap { (feed, stop) ->
            try {
                repo.liveArrivals(feed, stop, false)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                emptyList()
            }
        }
            .distinctBy { Triple(it.line, it.destination, it.time) }
            .sortedBy { it.time }
            .take(8)
        currentCoroutineContext().ensureActive() // un cálculo cancelado no pinta nada
        if (arrivals.isNotEmpty()) _state.update { it.copy(live = arrivals, liveStation = origin?.name) }
    }

    /** Estación para un texto escrito; si no hay ninguna, deja el error y devuelve null. */
    private suspend fun resolveTyped(field: Field, text: String, network: PlanNetwork): PlaceChoice? {
        val hit = PlannerFormat.bestHit(text, repo.searchPlaces(text, network))
        if (hit == null) {
            _state.update { it.copy(loading = false, error = "No hay ninguna estación «${text.trim()}» en las redes elegidas.") }
            return null
        }
        val choice = PlaceChoice(hit.name, hit.place, hit.lat, hit.lon)
        _state.update {
            when (field) {
                Field.ORIGIN -> it.copy(origin = choice, originText = choice.name)
                Field.DESTINATION -> it.copy(destination = choice, destText = choice.name)
            }
        }
        return choice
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

