# Fase 6 – Guía de pruebas dinámicas

Solo sobre **tu** app EgTrans, en un entorno de pruebas. **No se ha podido ejecutar en esta auditoría**: el emulador de este entorno no tiene aceleración por hardware y Android no terminó de arrancar (ver «No verificado» del informe). Hazlas en tu móvil o en un emulador con aceleración.

## Preparación
- [ ] Emulador con imagen *Google APIs* (no *Google Play*, para poder usar `adb root`) o móvil de pruebas.
- [ ] Instala la build de depuración: `./gradlew :app:installDebug`.

## Almacenamiento
- [ ] Guarda unas credenciales EMT y una clave NAP de prueba.
- [ ] `adb shell run-as es.egtrans.app ls -R /data/data/es.egtrans.app` — localiza `files/datastore/ajustes.preferences_pb`.
- [ ] `adb shell run-as es.egtrans.app cat files/datastore/ajustes.preferences_pb | strings` — **la contraseña, la passKey y la clave NAP no deben aparecer en claro**; sí el email y el X-ClientId.
- [ ] `adb backup -f eg.ab es.egtrans.app` (o `bmgr backupnow`) — debe salir vacío: las copias están desactivadas.
- [ ] La base de datos `egtrans.sqlite` solo debe contener horarios públicos.

## Registros
- [ ] `adb logcat --pid=$(adb shell pidof es.egtrans.app)` mientras guardas credenciales, consultas la EMT y descargas datos: no debe aparecer ninguna contraseña, passKey, clave NAP ni `accessToken`.

## Teclado (STO-001)
- [ ] Escribe una passKey ficticia; después, en otra app, comprueba que el teclado no la sugiere. Repite tras aplicar la corrección.

## Cifrado
- [ ] Guarda la misma clave NAP dos veces y compara el valor cifrado en `ajustes.preferences_pb`: debe ser distinto cada vez (IV nuevo).
- [ ] Borra los datos de la app (Ajustes → Apps → EgTrans → Borrar almacenamiento): la clave del Keystore se elimina y la app debe pedir de nuevo las credenciales sin cerrarse.
- [ ] Con root sobre **tu** build de depuración y Frida, puedes observar `Cipher.init`: el modo debe ser `AES/GCM/NoPadding` y el IV distinto en cada cifrado.

## Red
- [ ] Con un proxy de inspección (mitmproxy) y **sin** instalar su CA, la app debe fallar con «Sin conexión con la fuente de datos» (la validación TLS funciona).
- [ ] Comprueba que no hay ninguna petición `http://` en claro.

## Plataforma
- [ ] `adb shell am start -n es.egtrans.app/.MainActivity -d "x://inyectado"`: la app debe abrirse normalmente e ignorar el dato (no hay deep links).
