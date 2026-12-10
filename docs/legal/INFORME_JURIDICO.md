# Nota jurídica — EgTrans

**Fecha de referencia:** 10/12/2026 · **Alcance:** app Android de código
abierto, gratuita y sin servidor, que muestra horarios y tiempo real de
transporte público en España.

> Borrador profesional para revisión por un abogado colegiado. No sustituye
> el asesoramiento sobre un caso concreto. Las fechas y condiciones se han
> contrastado con las fuentes citadas a la fecha indicada.

## Resumen en lenguaje llano

- **Licencia del código:** MIT **o** Apache-2.0, a elección de quien la use.
  Es la opción más permisiva y la habitual en Rust. Todas las dependencias
  son compatibles; se comprueba automáticamente con `cargo deny`.
- **Datos:** se pueden reutilizar, también con fines comerciales, siempre que
  la app cite cada fuente como pide su licencia, no use logotipos, no sugiera
  patrocinio y no falsee los datos. La app ya muestra las atribuciones exactas.
- **EMT:** cada usuario debe usar **su propia** cuenta de MobilityLabs. Nunca
  publiques la app con una clave compartida.
- **Privacidad:** al no haber servidor, el desarrollador no trata datos
  personales. Aun así, Google Play exige una política de privacidad y el
  formulario de seguridad de datos: el borrador está en `PRIVACY.md`.
- **Antes de publicar:** busca la marca «EgTrans» en OEPM/EUIPO, añade un
  correo de contacto y crea tu propia clave de firma.

## 1. Hechos y calificación

- Software distribuido (APK) por su autor, persona física, con domicilio en
  España (hipótesis). Gratuito, sin publicidad ni compras. Destinatarios:
  usuarios finales (consumidores) en España.
- Sin servidor: el dispositivo descarga los datos de las fuentes oficiales,
  los guarda en local y consulta las API de tiempo real.
- Datos personales tratados en el dispositivo: ubicación puntual (opcional) y
  credenciales de terceros (EMT, NAP), cifradas con el Android Keystore.

## 2. Propiedad intelectual del software

- El software está protegido como obra literaria (Directiva 2009/24/CE; arts.
  95–104 TRLPI). La titularidad es de quien lo escribe. **Si colaboran
  terceros**, no hay cesión automática (arts. 43 y 45 TRLPI): las
  contribuciones quedan bajo la licencia del proyecto por la regla «inbound =
  outbound» del art. 5 de Apache-2.0. Recomendación: añadir un DCO
  (`Signed-off-by`) en `CONTRIBUTING.md`.
- **Doble licencia MIT OR Apache-2.0:** quien la use elige una. Apache-2.0
  añade una licencia expresa de patentes (art. 3) y obliga a conservar el
  `NOTICE`.
- **Dependencias** (verificadas con `cargo deny check licenses`): permisivas
  (MIT, Apache-2.0, BSD-3, ISC, Zlib, BSL-1.0, Unicode-3.0,
  CDLA-Permissive-2.0) y una de **copyleft débil a nivel de fichero:
  UniFFI (MPL-2.0)**. La MPL-2.0 permite integrarla en una obra mayor con otra
  licencia (secc. 3.3), siempre que el código fuente de los ficheros MPL siga
  disponible. Se cumple al no modificarlos y enlazar su repositorio en
  `NOTICE`. JNA tiene licencia dual; se elige Apache-2.0. **No hay GPL ni
  AGPL.**
- **Distribución de binarios:** MIT, BSD, ISC y Apache exigen incluir los
  avisos de copyright. La app los muestra en «Datos > Licencias de código
  abierto», generados con `scripts/third_party_licenses.py`.

## 3. Reutilización de datos del sector público

Base: Ley 37/2007 de reutilización de la información del sector público y RD
1495/2011, más las licencias de cada portal (detalle en `DATA_SOURCES.md`).

| Fuente | Condición crítica | Cumplimiento en EgTrans |
|---|---|---|
| Renfe | Citar la fuente y la fecha de actualización; no desnaturalizar | «Origen de los datos: Renfe Operadora» + hora |
| CRTM | «Powered by CRTM» con enlace; indicar «datos explotados»; compartir igual al redistribuir datos | Atribución literal; no se redistribuyen datos |
| EMT | Identificador personal y confidencial; «Powered by EMT de Madrid»; borrar los datos al terminar | Cuenta del usuario cifrada; borrado desde «Datos» |
| NAP | «Powered by MITRAMS»; prevalece la licencia más restrictiva | Atribución literal; clave del usuario |
| OSM / OpenFreeMap | «© OpenMapTiles», «Data from OpenStreetMap» | Control de atribución de MapLibre + «Acerca de» |

**Zona gris:** el «compartir igual» del CRTM y del NAP se activa al compartir
los datos, no al mostrarlos. Si algún día se publica un mirror o un
conjunto procesado, habrá que publicarlo con la misma licencia.

## 4. Marcas

- Mencionar Renfe, AVE, Metro de Madrid, EMT u OUIGO para identificar el
  servicio es un uso descriptivo permitido (art. 37 Ley 17/2001 de Marcas;
  art. 14 Reglamento (UE) 2017/1001) si es conforme a las prácticas leales y no
  sugiere vínculo comercial. La app **no usa logotipos** e incluye un aviso de
  no afiliación.
- No uses nombres de operadores en el nombre ni en el icono de la app ni en
  la ficha de Play (por ejemplo, «Renfe en directo»).
- Busca «EgTrans» en TMview, OEPM y EUIPO antes de lanzarla. Valora
  registrarla en las clases 9 y 39/42 si el proyecto crece.

## 5. Protección de datos (RGPD / LOPDGDD)

- Al no haber servidor, el desarrollador no determina fines ni medios de un
  tratamiento que llegue a realizar (art. 4.7 RGPD; Directrices EDPB 07/2020
  sobre responsable y encargado). Los tratamientos en el dispositivo están
  bajo el control del usuario. **Opinión del despacho:** el riesgo de que se
  califique al desarrollador como responsable es bajo, pero cambiaría si se
  añade analítica, informes de fallos o un servidor.
- Cada servicio externo (EMT, Renfe, CRTM/Esri, OpenFreeMap/Cloudflare) es
  responsable de lo que recibe. Esto se informa en `PRIVACY.md`.
- **Ubicación:** permiso en el momento de uso, cálculo local y sin guardarla
  (minimización, art. 5.1.c RGPD).
- **Seguridad** (art. 32 RGPD): AES-256-GCM con clave no exportable del
  Keystore, copia de seguridad en la nube desactivada y conexiones solo por
  TLS.
- **Google Play:** política de privacidad pública con URL, formulario de
  seguridad de datos («no se recogen datos»; la ubicación se trata solo en el
  dispositivo) y declaración del permiso de ubicación.

## 6. Otras normas

- **LSSI (Ley 34/2002):** sin actividad económica, su aplicación es dudosa.
  Si se monetiza, hay que identificar al prestador (art. 10).
- **Reglamento de Ciberresiliencia (UE) 2024/2847:** el software libre que no
  se suministra en una actividad comercial queda fuera. Si la app se monetiza,
  pasa a ser un «producto con elementos digitales»: las obligaciones de
  notificación se aplican desde el 11/09/2026 y el resto desde el 11/12/2027.
- **Accesibilidad (Directiva (UE) 2019/882; Ley 11/2023):** obliga a los
  operadores de transporte y no a una app independiente y gratuita. Aun así se
  siguen buenas prácticas (descripciones para lectores de pantalla y retraso
  indicado con texto además de color).
- **Responsabilidad:** las licencias MIT/Apache excluyen las garantías, y las
  fuentes también. La app avisa de que la información puede contener errores
  y remite a la información oficial. No se ha verificado hasta qué punto esa
  exclusión vale frente a consumidores en una app gratuita: es una zona gris,
  pero el riesgo práctico es bajo.

## 7. Matriz de riesgos

| Riesgo | Probabilidad | Impacto | Semáforo | Mitigación |
|---|---|---|---|---|
| Falta de atribución o atribución incorrecta de datos | Baja | Medio (bloqueo de acceso) | 🟢 | Atribuciones literales en la app y en `DATA_SOURCES.md` |
| Clave EMT compartida o filtrada | Baja | Medio | 🟢 | Credenciales por usuario, cifradas |
| Cambio de las condiciones de una fuente | Media | Medio | 🟡 | Revisar las condiciones antes de cada versión |
| Conflicto de marca con «EgTrans» | Desconocida | Alto | 🟡 | Búsqueda de anterioridades antes de publicar |
| Incumplimiento de licencias de dependencias | Baja | Medio | 🟢 | `cargo deny` en CI y avisos en la app |
| Reclamación por información errónea | Baja | Bajo | 🟢 | Exclusión de garantías y aviso de consultar la información oficial |
| Monetización sin adaptar CRA/LSSI/RGPD | Media si se monetiza | Alto | 🟡 | Revisión jurídica antes de añadir anuncios o pagos |

## 8. Siguientes pasos

1. Búsqueda de anterioridades de «EgTrans» (TMview, OEPM, EUIPO).
2. Completar el contacto en `PRIVACY.md` y publicarla en una URL pública
   (por ejemplo, GitHub Pages).
3. Añadir `CONTRIBUTING.md` con DCO si va a haber colaboradores.
4. Revisar `DATA_SOURCES.md` en cada versión.
5. Si se monetiza: nueva revisión (CRA, LSSI, RGPD, consumo).

*Fuentes consultadas el 10/12/2026: licencia CRTM (crtm.es/licencia-de-uso),
licencia NAP (nap.transportes.gob.es/licencia-datos), aviso legal Renfe
(data.renfe.com/legal), términos MobilityLabs EMT
(mobilitylabs.emtmadrid.es/sip/terms-of-use), términos OpenFreeMap
(openfreemap.org/tos); calendario CRA según EUR-Lex y notas de CMS y Matheson.*
