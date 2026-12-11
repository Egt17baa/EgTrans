# Metro de Valencia y Metro de Barcelona (v0.5.0)

## Qué y por qué

El usuario quiere ver en EgTrans el Metro de Valencia y el de Barcelona igual que ya ve
Metro de Madrid: líneas, estaciones en orden, mapa, transbordos, horario y tiempo real.
«Así como está»: el resto de la app no cambia.

## Fuentes

| Red | Horarios | Tiempo real | Clave |
|---|---|---|---|
| Metrovalencia (FGV): metro 1, 2, 3, 5, 7, 9 y tranvía 4, 6, 8, 10 | GTFS público de FGV, `www.metrovalencia.es/google_transit_feed/google_transit.zip` (~2 MB) | «Próximas salidas» que el Ajuntament de València publica en datos abiertos (CC BY 4.0, conjunto `fgv-estacions-estaciones`): `geoportal.valencia.es/geoportal-services/api/v1/salidas-metro.html?estacion=<código>&lang=es`. Página HTML; hasta 10 salidas con línea, destino y hora. El código de estación es el `stop_id` del GTFS | No |
| Metro de Barcelona (TMB) | GTFS de TMB, `api.tmb.cat/v1/static/datasets/gtfs.zip?app_id=…&app_key=…` (incluye autobuses: solo se importa el metro, `route_type` 1) | iTransit, `api.tmb.cat/v1/itransit/metro/estacions?estacions=<codi>&app_id=…&app_key=…` (JSON: `linies[].estacions[].linies_trajectes[].propers_trens[].temps_arribada`, epoch en ms) | Sí: cuenta gratuita del usuario en developer.tmb.cat (app_id y app_key), como la EMT |

Decisión del usuario: Barcelona funciona con la clave propia de cada usuario.

## Enfoques considerados

1. **Fuentes oficiales de cada operador (elegido).** Valencia sin clave; Barcelona con la
   clave del usuario. Mismo patrón que Madrid y la EMT.
2. Punto de Acceso Nacional para Barcelona: no se ha podido comprobar que tenga el GTFS de
   TMB, y el NAP no da tiempo real.
3. APIs privadas de las apps oficiales: descartado (no son datos abiertos).

## Diseño

- Núcleo: dos feeds nuevos en el catálogo (`fgv-metrovalencia`, `tmb-metro`) y dos tipos de
  tiempo real (`Metrovalencia`, `Tmb`). Las llegadas se devuelven con el mismo tipo que las
  del CRTM (`CrtmArrival`) para reutilizar la pantalla.
- Un feed puede limitarse a ciertos `route_type` al importar; las paradas que no usa
  ninguna línea importada se quitan (las de autobús de TMB).
- Códigos de estación de TMB: al sincronizar se descarga la lista de estaciones de metro
  (`/v1/transit/linies/metro/estacions`, GeoJSON con `CODI_ESTACIO`) y se guarda; para una
  parada se consultan las estaciones a menos de 150 m (máximo 6). Si esa lista no está, se
  usan las cifras del `stop_code`.
- Seguridad: las claves de TMB van en la URL (así lo exige TMB); nunca aparecen en los
  mensajes de error, solo se envían a `api.tmb.cat` y se guardan cifradas en el móvil
  (`SecretBox`, igual que la EMT y el NAP).
- Caché y límites como el CRTM: 30 s por estación, como mucho una consulta cada 10 s,
  tiempo de espera de 10 s y tamaño máximo de respuesta.
- App: nuevas redes en Líneas; en Datos, tarjeta «Metro de Barcelona (TMB)» para la clave;
  en la parada, el bloque de tiempo real sirve para CRTM, Metrovalencia y TMB.

## Lo que no se hace

- Autobuses de TMB, EMT València, Rodalies, FGC, TRAM de Barcelona.
- Avisos e incidencias.

## Riesgos conocidos

- Sin una clave de TMB no se ha podido probar Barcelona con datos reales: el formato del
  GTFS y de iTransit se ha tomado de proyectos públicos que los usan. Hay que comprobarlo
  en el móvil con la clave del usuario.
- La página de salidas de Valencia es HTML pensado para personas: si cambia, se muestra
  «sin tiempo real» y el horario sigue funcionando.
