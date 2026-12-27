# Política de privacidad de EgTrans

Fecha: 27/12/2026 · Versión 11

EgTrans es una app de código abierto **sin servidor propio**. Los autores de
EgTrans **no reciben, guardan ni tratan** ningún dato personal tuyo: todo se
procesa en tu dispositivo o lo envía la app directamente al servicio público
que corresponda.

## Qué datos maneja la app y dónde

| Dato | Para qué | Dónde se guarda | A quién se envía |
|---|---|---|---|
| Horarios y paradas | Consultas sin conexión | Solo en tu móvil (base de datos local) | Se descargan de Renfe, CRTM, NAP, FGV, Metro de Málaga, Metro de Sevilla, FGC, el Ajuntament de València (`opendata.vlci.valencia.es`) o la Generalitat Valenciana (`dadesobertes.gva.es`); si la fuente de Metro de Madrid o de la EMT de València no los da, de Mobility Database (`files.mobilitydatabase.org`) |
| Ubicación (opcional, solo si pulsas «Paradas cercanas» o, en el planificador, «Estación cercana como origen») | Buscar paradas o estaciones a tu alrededor | No se guarda | A nadie: el cálculo se hace en el móvil |
| Paradas favoritas | Acceso rápido | Solo en tu móvil | A nadie |
| Trayectos del planificador (origen, destino y los 5 últimos trayectos) | Calcular el viaje y repetirlo con un toque | Los 5 últimos, solo en tu móvil; se borran al borrar los datos de la app o desinstalarla | A nadie: el planificador calcula todo en el móvil con los horarios descargados |
| Correo y contraseña de EMT MobilityLabs, o X-ClientId/passKey (opcional) | Ver las llegadas de autobuses EMT | En tu móvil, cifrados con una clave del Android Keystore | Solo a la EMT (`openapi.emtmadrid.es`) para iniciar sesión |
| Código de la parada que estás viendo (tiempo real del CRTM, activado de serie) | Ver las próximas llegadas de Metro, Metro Ligero, autobuses interurbanos, urbanos y EMT | No se guarda (solo una caché de 30 s en memoria) | Solo al CRTM (`www.crtm.es`). Se puede desactivar en Datos y ajustes → «Tiempo real del CRTM» |
| Clave del NAP (opcional) | Descargar horarios de OUIGO y del Metro de Granada | En tu móvil, cifrada | Solo a `nap.transportes.gob.es` |
| Código de la estación de Metrovalencia que estás viendo | Ver sus próximas salidas | No se guarda (caché de 30 s en memoria) | Solo al Ajuntament de València (`geoportal.valencia.es`) |

La **descarga automática de horarios** (activada de serie, se puede desactivar
en Datos → «Actualizar horarios automáticamente») se conecta a los mismos
servicios que la descarga manual, sin enviar nada más:

- La primera vez descarga los trenes y metros. Con wifi, sin preguntar; con
  datos móviles, solo si pulsas «Ahora» en el aviso que dice cuántos MB son
  (si eliges «Solo con wifi», espera al wifi).
- Después, una vez al día y solo con wifi (cualquier red sin límite de datos),
  actualiza los horarios a punto de caducar: trenes, metros, autobuses de
  Madrid, autobuses de la EMT de València e interurbanos de la Comunitat
  Valenciana. La actualización diaria espera además a que la batería y el
  espacio libre del móvil no estén bajos.
- El botón «Actualizar ahora» descarga, con la conexión que tengas, solo las
  redes que el aviso dice que caducan.
- Con wifi se descargan y se mantienen al día solas todas las redes que no
  piden la clave del NAP (trenes, metros y autobuses de Madrid y Valencia). Si
  borras una en Datos, no se vuelve a bajar. Las que piden la clave del NAP
  (OUIGO y Metro de Granada) solo se descargan y actualizan cuando lo pides.
- Al actualizar una red se borran sus horarios anteriores y la app devuelve al
  móvil el espacio que ocupaban.
- En el planificador, si no hay trayecto por una línea que el CRTM publica sin
  horarios (como la línea 3 de Metro de Madrid), la app pide al CRTM los
  próximos trenes de la estación de origen, igual que en la pantalla de la
  parada y solo si el tiempo real del CRTM está activado.

Al usar la app, tu dispositivo se conecta directamente a estos servicios, que
reciben tu dirección IP y los datos técnicos de la conexión, como cualquier
visita web:

- Renfe (`ssl.renfe.com`, `gtfsrt.renfe.com`): horarios y tiempo real.
- Consorcio Regional de Transportes de Madrid (`crtm.maps.arcgis.com`, alojado
  por Esri): horarios.
- Consorcio Regional de Transportes de Madrid (`services5.arcgis.com`, alojado
  por Esri): al actualizar Metro, el recorrido de las líneas que los horarios
  oficiales publican sin viajes en los días descargados (hoy, la línea 3).
  Recibe solo el identificador de esas líneas y de las estaciones que faltan.
- Consorcio Regional de Transportes de Madrid (`www.crtm.es`): tiempo real de
  la parada que tienes abierta, al abrirla y cada 30 segundos mientras está en
  pantalla. Recibe el código de esa parada. Se puede desactivar.
- EMT Madrid (`openapi.emtmadrid.es`): llegadas, solo si configuras tu cuenta.
- FGV (`www.metrovalencia.es`): horarios de Metrovalencia, si los descargas.
- Ajuntament de València (`opendata.vlci.valencia.es`): horarios de los
  autobuses de la EMT de València (unos 16 MB).
- Generalitat Valenciana (`dadesobertes.gva.es`): horarios de los autobuses
  interurbanos de la Comunitat Valenciana (unos 17 MB; publica los 10 días
  siguientes y se actualiza con frecuencia).
- Ajuntament de València (`geoportal.valencia.es`): próximas salidas de la
  estación de Metrovalencia que tienes abierta, al abrirla y cada 30 segundos
  mientras está en pantalla. Recibe el código de esa estación.
- Metro de Málaga (`metromalaga.es`),
  Metro de Sevilla (`metro-sevilla.es`) y FGC (`www.fgc.cat`): sus horarios,
  solo si los descargas.
- Mobility Database (`files.mobilitydatabase.org`): copia pública de los
  horarios de Metro de Madrid y de la EMT de València, solo si la fuente oficial
  no los da. Recibe lo mismo que cualquier descarga (tu dirección IP y qué
  fichero pides); no se le envía ninguna clave.
- Ministerio de Transportes, NAP (`nap.transportes.gob.es`): solo si
  configuras una clave.
- OpenFreeMap (`tiles.openfreemap.org`, servido por Cloudflare): imágenes del mapa.

Cada uno es responsable de sus propios tratamientos según sus políticas de
privacidad. EgTrans no incluye publicidad, analítica, rastreadores ni SDK de
terceros que recojan datos.

## Permisos que pide la app

| Permiso | Para qué |
|---|---|
| Internet (`INTERNET`) y estado de la red (`ACCESS_NETWORK_STATE`) | Descargar horarios, tiempo real y mapas, y saber si hay conexión. |
| Ubicación aproximada o precisa (`ACCESS_COARSE_LOCATION`, `ACCESS_FINE_LOCATION`) | Solo si pulsas «Paradas cercanas» o «Estación cercana como origen»; Android te la pide en ese momento. |
| Ejecutar en segundo plano al encender el móvil y mantenerlo despierto (`RECEIVE_BOOT_COMPLETED`, `WAKE_LOCK`) | Los declara WorkManager (AndroidX) para la actualización diaria de horarios: que siga programada tras reiniciar el móvil y que la descarga no se corte. Son permisos normales que Android concede sin preguntar. |
| Servicio en primer plano de sincronización de datos (`FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_DATA_SYNC`) | Solo mientras se descargan los horarios que pides tú («Descargar», «Actualizar» o «Actualizar ahora»): así la descarga sigue aunque salgas de la app y la puedes cancelar desde la notificación. Las descargas automáticas no lo usan. Son permisos normales que Android concede sin preguntar. |
| Notificaciones (`POST_NOTIFICATIONS`) | Solo para la notificación con el progreso de la descarga y el botón «Cancelar». Android te lo pregunta cuando descargas o actualizas una red a mano, mientras no lo hayas concedido. Si lo rechazas, la descarga se hace igual: no verás la notificación, aunque Android sí muestra la descarga en curso en su lista de apps activas. EgTrans no envía otras notificaciones. |
| Estado del Wi-Fi (`ACCESS_WIFI_STATE`) | No lo usa el código de EgTrans: lo declara la biblioteca de mapas MapLibre, que lo incluye en todas las apps que la usan. Es un permiso normal que Android concede sin preguntar. |

La pantalla «Datos y ajustes», donde se escriben las credenciales, no permite
hacer capturas de pantalla y se ve en blanco en la vista de apps recientes.

## Cambios de la versión 11

- Nuevo destino: `files.mobilitydatabase.org`, como copia de reserva de los
  horarios de Metro de Madrid (el CRTM ya no permite descargarlos) y de la EMT
  de València.
- Se retira Metro Bilbao: la app borra sus horarios y ya no se conecta a
  `cms.metrobilbao.eus`.

## Cambios de la versión 10

- Las descargas de horarios que pides tú muestran una notificación con su
  progreso y un botón «Cancelar». Para ello, la app declara un servicio en
  primer plano de sincronización de datos y pide permiso para mostrar
  notificaciones (es opcional).
- Para continuar una descarga cortada, la app guarda en el móvil el trozo ya
  descargado y la dirección del fichero, con la fecha y la versión que dio la
  fuente (sin claves ni credenciales). Pasado un día desde el primer intento
  ya no se usa, y se borra la siguiente vez que se abre la app o se descarga
  esa red. También se borra al terminar la descarga, al borrar la red o al
  desinstalar la app.
- No se envían datos nuevos a nadie más. Al continuar una descarga, la app
  solo le dice a la misma fuente desde qué punto seguir y qué versión del
  fichero tenía (el dato que esa fuente le dio antes).

## Cambios de la versión 9

- Nuevas fuentes: autobuses de la EMT de València (Ajuntament de València) e
  interurbanos de la Comunitat Valenciana (Generalitat Valenciana): el móvil
  se conecta a `opendata.vlci.valencia.es` y `dadesobertes.gva.es`.
- Con wifi se descargan solas todas las redes que no piden la clave del NAP;
  las del NAP, solo cuando lo pides.

## Cambios de la versión 8

- Los metros de otras ciudades se descargan solos con wifi.
- El planificador puede consultar el tiempo real del CRTM de la estación de
  origen (mismo servicio y mismos datos que la pantalla de la parada).

## Cambios de la versión 7

- Se retira el Metro de Barcelona (TMB). Al actualizar, la app borra sus
  horarios y las claves de TMB que tuvieras guardadas; ya no se conecta a
  `api.tmb.cat`.

## Copias de seguridad

La app desactiva la copia de seguridad en la nube de Android. Tus credenciales
no salen del dispositivo y no se pueden restaurar en otro móvil.

## Tus derechos

Puedes borrar todos los datos en cualquier momento desde **Datos** (borrar
conjuntos o credenciales) o desinstalando la app. Como los autores no tienen
tus datos, para ejercer tus derechos (RGPD, arts. 15–22) frente a la EMT,
Renfe u otros servicios, dirígete a ellos. Puedes presentar una reclamación
ante la Agencia Española de Protección de Datos (www.aepd.es).

## Contacto

[NOTA: añadir el correo de contacto del responsable de la publicación antes de
subir la app a Google Play. Play exige un contacto del desarrollador.]
