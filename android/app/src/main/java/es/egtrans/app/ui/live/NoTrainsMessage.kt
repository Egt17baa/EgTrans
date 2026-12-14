package es.egtrans.app.ui.live

/**
 * Título y texto cuando la lista de trenes en directo está vacía. [anyTrain]: Renfe ha
 * devuelto algún tren (y el filtro los oculta). [hour]: hora local (0–23). Una lista vacía
 * de Renfe no es un fallo de la app: de madrugada no circula ningún tren.
 */
fun noTrainsMessage(error: Boolean, anyTrain: Boolean, hour: Int): Pair<String, String> = when {
    error -> "Sin trenes" to "No se han podido obtener los datos."
    anyTrain -> "Sin trenes" to "No hay trenes que coincidan."
    hour in 0..4 -> "Ahora no circula ningún tren" to "De madrugada no hay servicio: vuelve a mirar a partir de las 5."
    else -> "Ahora no circula ningún tren" to
        "Renfe no informa ahora de ningún tren en circulación. Desliza hacia abajo para actualizar."
}
