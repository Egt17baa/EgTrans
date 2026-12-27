# Cambios

## v0.10.0 — Sin publicar

- **Metro de Madrid vuelve a descargarse.** El CRTM ha retirado el acceso
  público a los horarios de Metro (responde HTTP 403, comprobado el
  27/12/2026) y la app no podía bajarlos. Ahora prueba primero la fuente
  oficial y, si no los da, usa la última copia pública, archivada por Mobility
  Database (publicada por el CRTM el 27/05/2025): la tarjeta de la red avisa de
  que es una copia y de que los horarios son aproximados. El tiempo real del
  CRTM sigue funcionando.
- **EMT València** también tiene copia de reserva, por si falla su portal. La
  copia nunca sustituye a unos horarios oficiales que aún sirven.
- **En directo:** si Renfe deja de dar solo la posición de los trenes, la app ya
  no dice «Ahora no circula ningún tren»: enseña las últimas posiciones durante
  2 minutos y después avisa del fallo.
- **Mensajes:** si una fuente sin clave rechaza la descarga, ya no se culpa a
  «la clave o la cuenta».
- PRIVACY.md: versión 11.

### Retirado
- **Metro Bilbao:** se quita de la app. Al actualizar se borran sus horarios y
  dejan de verse sus paradas favoritas y sus trayectos recientes.

## v0.9.1 — 14/12/2026

- **En directo, sin trenes:** cuando Renfe no informa de ningún tren en
  circulación, la pantalla lo dice claramente («Ahora no circula ningún tren»)
  en vez de «No hay trenes que coincidan». De madrugada explica que no hay
  servicio hasta las 5. Si hay trenes pero el filtro los oculta, se sigue
  diciendo «No hay trenes que coincidan».

## v0.9.0 — Sin publicar

Descargas más robustas y avisos más claros.

- **Notificación y «Cancelar»:** las descargas que pides tú («Descargar»,
  «Actualizar» o «Actualizar ahora») siguen aunque salgas de la app y muestran
  una notificación con su progreso. Se pueden cancelar desde la notificación,
  desde la tarjeta de la red o desde el aviso de descarga; al cancelar,
  conservas los horarios que tenías. La app pide permiso para las
  notificaciones al descargar una red a mano, mientras no lo hayas concedido;
  si dices que no, la descarga funciona igual. Las descargas automáticas no
  muestran notificación.
- **Descargas cortadas:** si se corta la conexión, en las fuentes que lo
  admiten (casi todas las del catálogo, comprobado el 13/12/2026) la descarga
  continúa desde donde se quedó durante un día. Si el fichero cambió entre
  medias y no casa, se vuelve a bajar entero.
- **Redes rechazadas:** si una fuente publica datos no válidos, esa red no
  se vuelve a bajar sola en 3 días. La tarjeta lo avisa y, con «Actualizar»,
  puedes intentarlo antes.
- **Filas omitidas:** la tarjeta de cada red avisa si al importar se dejaron
  fuera filas no válidas de la fuente. En las pruebas del 13/12/2026 con 12
  fuentes no se omitió ninguna.
- **Mensajes de error:** los de las descargas y consultas son textos propios
  en español. Ya no se muestra lo que manda el servidor (por ejemplo, la
  descripción de un error de la EMT) ni identificadores internos de los datos.
- **«Descargar» y «Actualizar»** en la tarjeta de una red funcionan aunque la
  descarga automática esté apagada o los horarios estén al día. Si una red del
  NAP no tiene clave, la tarjeta lo dice.
- PRIVACY.md: versión 10 (permisos de notificación y de servicio en primer
  plano, y descargas a medias).

## v0.8.2 — Sin publicar

Correcciones de una revisión de seguridad interna de la 0.8.1. Según esa
revisión, ninguno de estos fallos permitía leer tus datos ni tus claves: unos
datos o una conexión manipulados podían cerrar la app o dejarla bloqueada.

- **Conexiones colgadas:** si un servidor deja de mandar datos durante 30
  segundos (60 en las descargas de horarios, para pasar un túnel), la conexión
  se corta. Las llegadas de la EMT esperan como mucho 15 segundos y una
  descarga, 30 minutos. Antes podían quedarse esperando para siempre y
  bloquear las demás actualizaciones. Una descarga cortada se reintenta como
  fallo de red y la app lo explica en español.
- **Horarios manipulados:** se rechazan las filas de más de 256 KB y los feeds
  de más de 4 GB descomprimidos, se saltan las filas con identificadores de más
  de 255 bytes o campos absurdamente largos, y los nombres y códigos se
  recortan a 200 caracteres. En las pruebas, un zip
  manipulado de 400 KB llegaba a ocupar 2,8 GB de memoria; ahora queda dentro
  de estos límites. Si se rechaza, se conservan los horarios que tenías. Con
  los datos que publican hoy las fuentes, estos límites no se notan (ver
  DATA_SOURCES.md).
- **Calendarios enormes:** como mucho 100 000 periodos, 2 millones de fechas
  sueltas y un millón de días de servicio, y fechas entre los años 2000 y 2100.
  Calcular el horario aproximado de una red caducada gasta mucha menos memoria
  (de 1 GB a 12 MB en el peor caso medido).
- **Tiempo real de Renfe:** respuestas de 16 MB como mucho y un tope de
  elementos por lista (1 000 paradas o afectados por aviso) y por mensaje
  (200 000). Las respuestas de la EMT, 2 MB como mucho. Se reutiliza sin copiarlo en cada consulta.
- **Borrar una red:** si falla (por ejemplo, con el disco lleno), se deshace
  del todo.
- **«Acerca de»:** si no hay navegador, avisa en lugar de cerrar la app.
- **Atribución de FGC:** indica que los datos están modificados por EgTrans,
  como las de València y la Generalitat. DATA_SOURCES.md explica qué cambios
  técnicos se hacen al importar.

## v0.8.1 — Sin publicar

Correcciones de las revisiones de la 0.8.0 (ingeniero móvil, doctor Rust y
abogado digital).

- **Menos descargas:** cada red se actualiza cuando sus horarios acaban mañana,
  no cada día (con los 3 días por defecto, cada 2 días).
- **Espacio libre:** antes de bajar cada red se comprueba que quepa (unas 4
  veces su tamaño más 100 MB). Si no cabe, se salta y la app avisa. La
  actualización diaria espera a que el espacio y la batería no estén bajos.
- **Descargas largas:** antes de los 10 minutos en que Android para un trabajo
  en segundo plano, las redes que faltan siguen en otro trabajo.
- **OUIGO y Metro de Granada:** si sus horarios caducan, se avisa (se
  actualizan con un toque, porque piden la clave del NAP).
- **Espacio en el disco sin gastar memoria:** las bases nuevas devuelven poco
  a poco el espacio de lo borrado, sin copiar la base entera a memoria. El
  diario se vacía aunque compactar falle. Borrar una red ya no bloquea la app
  mientras se compacta.
- **Planificador:** la búsqueda con autobuses es unas 50 veces más rápida. Un
  lugar como «Sol - Sevilla» ya no se llama «Sevilla» ni se junta con la calle
  cruzada. Si solo tienes autobuses descargados, empieza en «Autobuses». Un
  lugar sigue funcionando aunque se borre una de sus redes.
- **Atribución:** los autobuses de València y de la Generalitat citan su fuente
  («Fuente de los datos: … – Dades Obertes», CC BY 4.0 con enlace) y la fecha
  en que se obtuvieron los datos, y no al Ministerio. «Acerca de», README,
  PRIVACY y DATA_SOURCES lo recogen, con el aviso de que la app no está
  afiliada ni patrocinada por esas administraciones.

## v0.8.0 — Sin publicar

### Novedades
- **Autobuses de Valencia:** EMT València (todas sus líneas) e interurbanos de
  la Comunitat Valenciana, con datos abiertos del Ajuntament y de la
  Generalitat. Salen en Líneas, Paradas y el planificador.
- **Planificador con «Autobuses»:** nuevo botón junto a Todo, Cercanías y
  Metro, con el mismo diseño, que calcula trayectos con todos los autobuses de
  la app (EMT Madrid, interurbanos y urbanos de Madrid, EMT València e
  interurbanos de la Comunitat Valenciana).
- **Todo se actualiza solo con wifi:** se descargan y se mantienen al día
  todas las redes que no piden la clave del NAP, autobuses incluidos. Las del
  NAP (OUIGO y Metro de Granada) se actualizan a mano. Las redes que borres no
  vuelven a bajarse.
- **Menos espacio en el móvil:** al actualizar o borrar una red se borran sus
  datos anteriores y la app devuelve al móvil el espacio que ocupaban; las
  descargas que quedaron a medias se borran al abrir la app.

### Pendiente
- MetroBus y los autobuses metropolitanos de Valencia: la Generalitat no los
  publica en datos abiertos.

## v0.7.1 — Sin publicar

### Novedades
- **Planificador:**
  - Las sugerencias salen justo debajo del campo que escribes (antes el
    teclado las tapaba), con la red de cada estación y sus líneas, y solo de
    la red elegida (Todo, Cercanías o Metro).
  - El propio campo predice la estación mientras escribes: completa el nombre
    en gris y dice debajo de qué red es (metro o Cercanías). «Listo» en el
    teclado la acepta.
  - «Calcular» funciona escribiendo el nombre, sin tener que tocar una
    sugerencia; con una errata avisa en vez de elegir otra estación.
  - Al cambiar entre Todo, Cercanías y Metro, el planificador queda limpio.
  - Mapa del primer trayecto encima de los resultados.
  - Si no hay trayecto por una línea que el CRTM publica sin horarios (línea 3
    de Metro de Madrid), lo explica y enseña sus próximos trenes en tiempo real.
- **Metros de otras ciudades:** se descargan solos con wifi (Granada, con la
  clave del NAP), también si ya tenías la app.
- **Insignias grises más visibles:** la línea 6 de Metro de Madrid (y otras
  grises u oscuras) se dibuja en un gris claro con el número en negro (con el
  tema claro, en un gris más oscuro).
- **Mapas más legibles:** las líneas de color claro (blanco de AVANT, gris,
  amarillo) se oscurecen sobre el mapa y todas llevan un borde blanco.

### Correcciones
- Un lugar buscado con un selector (p. ej. un reciente de Metro) sirve también
  con otro.
- Solo se culpa a una línea sin horarios cuando el origen o el destino no
  tienen ningún otro tren, y nunca con una red que no la incluye.
- Escribir, intercambiar o usar «cerca de mí» mientras se calcula cancela el
  cálculo anterior en lugar de pisar lo escrito.
- Los minutos del tiempo real del planificador se actualizan solos.
- **Líneas:** «Interurbanos de Madrid», «Urbanos de la Comunidad de Madrid» y
  «EMT Madrid».

## v0.7.0 — Sin publicar

### Novedades
- **Metros de otras ciudades:** Metro Bilbao, Metro de Málaga, Metro de
  Sevilla, FGC (metro L6, L7, L8 y L12 y trenes S y R de Barcelona) y Metro de
  Granada (este, con la clave gratuita del NAP). Se descargan en Datos y salen
  en Líneas, Paradas y el planificador.
- **Planificador:** arriba eliges «Todo», «Cercanías» (cualquier núcleo) o
  «Metro» (cualquier metro de cualquier ciudad). Si el origen o el destino no
  tienen estación de esa red, lo dice.
- **Mapas:** el detalle de un trayecto del planificador muestra el recorrido
  en el mapa, y la pantalla de una parada, su situación.
- **Barra de pestañas:** «En directo» y «Planificador» ya no se cortan.

### Retirado
- **Metro de Barcelona (TMB):** se quita de la app. Al actualizar se borran
  sus horarios y las claves de TMB guardadas en el móvil.

### Correcciones
- Atribuciones: «Powered by MITRAMS» enlaza a la web del Ministerio y la de
  FGC enlaza la licencia CC BY 4.0, como piden sus condiciones.
- Al encender la descarga automática se bajan ya, con wifi, las redes que falten.
- La descarga automática se reintenta como mucho 5 veces si falla por la red.
- Planificador: se exigen horarios del día en el origen y en el destino; de
  madrugada (antes de las 4:00) valen los del día anterior; se ignoran
  frecuencias absurdas (menos de 30 s o más de un día); los andenes sin
  coordenadas de una misma estación siempre se enlazan; los mensajes ya no
  muestran códigos internos de estación; una hora fuera de rango da un error
  claro.

## v0.6.0 — Sin publicar

### Novedades
- **Planificador:** nueva pestaña para ir de una estación a otra combinando
  Cercanías, Metro, Metro Ligero, Metrovalencia y Metro de Barcelona, con los
  transbordos a pie entre redes. Elige origen y destino (o «Estación cercana
  como origen»), «Salir a las» o «Llegar a las» una hora, y compara hasta 5
  alternativas: la que llega antes y las que tienen menos transbordos o
  permiten salir más tarde. Cada trayecto muestra las líneas, las paradas
  intermedias, el tiempo de cada transbordo y la hora de llegada. Todo se
  calcula en el móvil, sin conexión, con los horarios descargados. Guarda los
  5 últimos trayectos.
- **Descarga automática de horarios:** al abrir la app por primera vez se
  descargan Cercanías, trenes de larga distancia, Metro y Metro Ligero de
  Madrid y Metrovalencia (unos 25 MB). Con datos móviles pregunta antes,
  diciendo cuántos MB son («Ahora» o «Solo con wifi»). Después, una vez al día y solo con wifi, se
  actualizan los horarios que caducan en 2 días o menos; si no hay wifi, avisa
  de que caducan pronto con el botón «Actualizar ahora». El Metro de Barcelona
  se descarga solo al comprobar tus claves de TMB. Se puede desactivar en
  Datos → «Actualizar horarios automáticamente», y las redes que borres no se
  vuelven a descargar solas.

### Limitaciones
- **Línea 3 de Metro:** los horarios oficiales del CRTM no traen viajes, así
  que el planificador no la usa y avisa cuando el origen o el destino están en
  ella.

## v0.5.0 — Sin publicar

### Novedades
- **Metro de Valencia (Metrovalencia):** líneas 1, 2, 3, 5, 7 y 9 de metro y
  4, 6, 8 y 10 de tranvía, con sus estaciones en orden, mapa, transbordos y
  horarios de FGV. Cada estación muestra las próximas salidas que publica el
  Ajuntament de València en datos abiertos. Sin clave.
- **Metro de Barcelona (TMB):** líneas, estaciones, horarios y próximos trenes
  en tiempo real. TMB solo da sus datos a usuarios registrados: crea una
  aplicación gratuita en developer.tmb.cat y pon su app_id y app_key en
  Datos → «Metro de Barcelona (TMB)». La app_key se guarda cifrada.

## v0.4.2 — 11/12/2026

### Arreglos
- **Línea 3 de Metro:** ya muestra sus 19 estaciones en orden, de El Casar a
  Moncloa y al revés, con el mapa y los transbordos. Los horarios oficiales
  del CRTM no traen ningún viaje de la línea 3 desde su ampliación a El Casar,
  así que el recorrido se toma de los itinerarios que el CRTM publica en datos
  abiertos al actualizar Metro. No hay horarios oficiales: cada estación
  muestra el tiempo real del CRTM (que para la línea 3 solo da trenes hacia
  Moncloa). La línea 3 aparece además como transbordo en las demás líneas y en
  la búsqueda por estación («El Casar» → 3 y 12).
- **Tiempo real en los intercambiadores** (Sol, Moncloa…): al abrirlos desde
  una línea no salía ninguna previsión del CRTM. Ahora se consultan todos sus
  andenes y salen todas sus líneas.

## v0.4.1 — 11/12/2026

### Arreglos
- **Buscador de Líneas:** ahora también busca por estación. Por ejemplo,
  «Puente Alcocer» muestra la C5, con el aviso «Pasa por Puente Alcocer».
- **Búsqueda por palabras** en Líneas y en Paradas: no hace falta escribir el
  nombre exacto. Se ignoran «de», «la», «del»… y basta con el principio de
  cada palabra: «puente de al» encuentra Puente Alcocer y «martin arev»
  encuentra Doctor Martín Arévalo. Lo de antes sigue valiendo: un trozo del nombre
  («martin» → Chamartín) o un número de línea («5» → C5).

## v0.4.0 — 11/12/2026

### Novedades
- **Tiempo real del CRTM** en la pantalla de cada parada: próximas llegadas
  previstas de **Metro de Madrid** (también la línea 3, aunque no tenga
  horarios en los datos oficiales), **Metro Ligero**, **autobuses
  interurbanos y urbanos** y de la **EMT** si no tienes cuenta de
  MobilityLabs. Con el color de cada línea, los minutos que faltan y la hora.
  - Se consulta al abrir la parada y cada 30 segundos mientras la tienes en
    pantalla, nunca en segundo plano. Al deslizar hacia abajo se actualiza,
    como mucho una vez cada 10 segundos. Si el CRTM no responde, el horario
    se sigue viendo y la previsión anterior solo se muestra unos minutos y
    con aviso.
  - Se puede desactivar en Datos y ajustes → «Tiempo real del CRTM».
  - Es un servicio del CRTM sin documentar: puede cambiar o dejar de
    funcionar. Powered by CRTM.

### Arreglos
- **Paradas cercanas:** ya no se pierden al cambiar a Líneas, En directo o
  Datos, ni al abrir una parada y volver. Se conservan 10 minutos, y las
  favoritas se siguen viendo encima.

## v0.3.0 — 11/12/2026

### Novedades
- **Apariencia** (Datos y ajustes → Apariencia), con vista previa en vivo:
  - **Modo:** oscuro, claro o como el sistema.
  - **Estilo de los paneles:** sólido, vidrio, desenfocado, cristal o
    transparente.
  - **Paleta:** Noche (la de siempre), Océano, Bosque, Atardecer o una
    personalizada a partir del color que elijas.
  - Todas las combinaciones cumplen el contraste WCAG AA (4,5:1) en todos los
    colores de texto, sobre los paneles, sobre el fondo sin panel y bajo el
    reflejo de «Cristal»; el texto de los botones elige blanco o negro según
    su fondo.

### Cambios
- **Android 14 o superior.** Los móviles con Android 8 a 13 pueden seguir
  usando la v0.2.1.
- Por defecto la app sigue el modo claro u oscuro del sistema: si tienes el
  móvil en modo claro, la verás en claro. Para volver al aspecto de antes,
  elige «Oscuro» en Apariencia.
- **Líneas sin viajes en los datos oficiales** (como la línea 3 de Metro, que el
  CRTM no publica desde mayo de 2025): el aviso explica que es un fallo de los
  datos del operador, no que la línea esté cerrada, y que aparecerá al
  actualizar en cuanto lo corrijan.
- Las luces del fondo oscuro son algo más tenues y los colores de acento algo
  más claros, para que el texto se lea bien.

## v0.2.1 — 11/12/2026

### Correcciones
- **Estaciones sin salidas**: Carabanchel, Laguna, Carpetana, Conde de Casal,
  Acacias y otras estaciones de Metro cuyo andén el CRTM publica sin estación
  padre decían «Sin salidas» al abrirlas desde Líneas, Cerca o Buscar.
- **Horarios mezclados en el Metro**: con el GTFS del CRTM caducado, la app
  sumaba el horario de festivo al de cada día laborable (salían trenes «cada
  10» y «cada 15» a la vez). Ahora se usa el horario habitual de cada día de la
  semana.
- **Líneas circulares (Metro 6 y 12)**: los dos sentidos llevaban el mismo
  destino; ahora cada salida indica la siguiente estación («Circular →
  Usera») y no se pierde ningún tren cuando coinciden a la misma hora.
- **Trenes de Renfe repetidos**: algunos AVE, AVLO e Intercity aparecían dos
  veces en estaciones intermedias (p. ej. Ourense) porque Renfe publica el
  mismo tren dos veces.
- **Autobuses de EMT multiplicados**: EMT publica cada autobús con su hora real
  y además el intervalo de la franja; la app tomaba ese intervalo como plantilla
  e inventaba autobuses (varios por minuto). Ahora se usan las horas reales.
- **Interurbanos a la 01:00**: el CRTM publica unos 5.700 viajes de 69 líneas
  con todas las paradas a la misma hora (casi siempre 01:00). Se reconstruyen
  sus horas con otro viaje de la misma línea que haga las mismas paradas; si no
  lo hay, solo se muestra la salida de cabecera (su hora real) y el resto de
  paradas aparecen «sin hora» («—») en el detalle del viaje.
- **AVE y larga distancia en directo sin datos**: Renfe cambia la fecha del
  final del identificador de cada viaje cada vez que regenera su horario, así
  que en cuanto el horario descargado tenía un día ningún tren en directo
  enlazaba con él (salían sin origen, destino ni detalle, y no se encontraban
  buscando una estación). Ahora se enlazan por número de tren y variante.
- **Trenes repetidos en el mapa en directo**: un mismo tren publicado con varios
  viajes aparece una sola vez.

## v0.2.0 — 11/12/2026

### Novedades
- **Tema «Aurora»**: fondo oscuro con luces de neón, tarjetas y barra de
  pestañas de cristal esmerilado (desenfoque real en Android 12+).
- **Pestaña «Líneas»**: Metro, Metro Ligero, tranvía, EMT, interurbanos,
  Cercanías (por núcleo) y AVE/AVLO/Intercity/Avant/Regionales. Cada línea
  muestra sus paradas en orden por sentido (las circulares, como la L6, en sus
  dos sentidos), el mapa y los transbordos de cada parada con su misma red y
  con otras redes de tren, metro y tranvía.

### Seguridad (auditoría en `auditoria/INFORME.md`)
- Solo HTTPS; las claves y contraseñas nunca se reenvían en redirecciones a
  otro servidor.
- La sesión de la EMT se cierra al borrar o cambiar la cuenta y dura como
  máximo 24 h.
- Nuevo formato de cifrado de credenciales (AAD por campo, StrongBox si lo
  hay) con migración automática; si una credencial no se puede leer, la app
  pide volver a introducirla.
- Teclado de contraseña sin sugerencias y pantalla de ajustes protegida
  frente a capturas.
- Confianza en las autoridades de certificación del sistema Android.
- Firma de la APK aislada en un workflow propio; dependencias de Gradle y
  acciones de GitHub verificadas por SHA.

### Privacidad
- `PRIVACY.md` (versión 2) explica todos los permisos de la app.

## v0.1.0
- Primera versión: horarios GTFS, tiempo real de Renfe, llegadas de la EMT,
  paradas cercanas y favoritas.
