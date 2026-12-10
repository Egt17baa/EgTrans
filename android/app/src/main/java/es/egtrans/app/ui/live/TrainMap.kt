package es.egtrans.app.ui.live

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import es.egtrans.app.ui.common.MapPoint
import es.egtrans.app.ui.common.RailMap
import uniffi.egtrans_core.LiveTrain

@Composable
fun TrainMap(trains: List<LiveTrain>, onTrainClick: (LiveTrain) -> Unit) {
    val byId = remember(trains) { trains.associateBy { it.tripId } }
    val pts = remember(trains) {
        trains.map { MapPoint(it.tripId, it.lat, it.lon, it.color, listOfNotNull(it.line, it.trainNumber).joinToString(" ")) }
    }
    RailMap(points = pts, modifier = Modifier.fillMaxSize(), onPointClick = { id -> byId[id]?.let(onTrainClick) })
}
