# Cómo contribuir

¡Gracias por ayudar! Antes de enviar cambios:

1. Ejecuta en `core/`: `cargo fmt`, `cargo clippy --all-targets`, `cargo test`
   y `cargo deny check`.
2. Comprueba que la app compila: `cd android && ./gradlew :app:assembleDebug -PrustAbis=arm64-v8a`.
3. No añadas dependencias con licencias GPL, AGPL ni *source-available*.
   La lista de licencias permitidas está en `core/deny.toml`.
4. No subas claves de API, contraseñas ni ficheros de datos GTFS.

## Licencia de las contribuciones

Salvo que digas lo contrario, cualquier contribución que envíes para incluirla
en el proyecto se licencia como **MIT OR Apache-2.0**, sin condiciones
adicionales (art. 5 de la Licencia Apache 2.0).

Firma tus commits con el *Developer Certificate of Origin*
(<https://developercertificate.org>) usando `git commit -s`.
