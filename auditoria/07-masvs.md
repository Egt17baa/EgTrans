# Fase 7 – Mapeo a MASVS v2

Cuando no hay certeza sobre el identificador exacto del control, se indica solo la categoría.

| ID | Hallazgo | MASVS |
|---|---|---|
| CRY-001 | Credenciales reenviadas en redirecciones HTTP | MASVS-NETWORK-1 |
| CRY-002 | Token EMT en caché tras borrar o cambiar credenciales | MASVS-AUTH (gestión de sesión) |
| CRY-003 | GCM sin AAD: cifrados intercambiables entre campos | MASVS-CRYPTO-1 |
| CRY-004 | Sin versión de esquema ni plan de rotación | MASVS-CRYPTO-2 |
| CRY-005 | `decrypt` mezcla manipulación y clave perdida; crea claves al leer | MASVS-CRYPTO-2 / MASVS-CODE |
| CRY-006 | Fallo del Keystore al cifrar cierra la app | MASVS-CODE (robustez) |
| CRY-007 | Generación de clave no sincronizada | MASVS-CRYPTO-2 |
| CRY-008 | Sin StrongBox | MASVS-CRYPTO-2 |
| CRY-009 | Secretos en `String` y buffers sin poner a cero | MASVS-STORAGE (memoria) |
| CRY-010 | `Debug` derivado en `EmtCredentials` | MASVS-STORAGE-2 (prevención de fugas por logs) |
| CRY-011 | `SSL_CERT_FILE` reemplaza las raíces también en Android | MASVS-NETWORK-1 |
| STO-001 (= CRY-012) | Teclado puede aprender passKey y clave NAP | MASVS-STORAGE-2 |
| STO-002 | Sin `FLAG_SECURE` en la pantalla de credenciales | MASVS-PLATFORM-3 |
| CRY-013 | Email y X-ClientId en claro | MASVS-STORAGE-1 |
| DEP-001 (H-01) | Secretos de firma accesibles en cualquier push/PR del repositorio | MASVS-CODE (cadena de suministro) |
| DEP-002 (H-02) | Contraseñas del keystore en el entorno de todo el build | MASVS-CODE (cadena de suministro) |
| DEP-003 (H-03) | `gradle-wrapper.jar` de otra versión | MASVS-CODE |
| DEP-004 (H-04) | Sin `distributionSha256Sum` | MASVS-CODE |
| DEP-005 (H-05) | Sin verificación de dependencias Gradle ni filtrado de repositorios | MASVS-CODE-3 |
| DEP-006 (H-06) | Acciones de GitHub sin fijar por SHA | MASVS-CODE (cadena de suministro) |
| DEP-007 (H-07) | `cargo-ndk` sin versión y caché en el job con secretos | MASVS-CODE (cadena de suministro) |
| DEP-008 (H-08) | Permiso `ACCESS_WIFI_STATE` de MapLibre no documentado | MASVS-PRIVACY |
| DEP-009 (H-09) | Artefactos Compose de JetBrains vía Haze | MASVS-CODE (informativo) |
| DEP-010 (H-10) | Raíces TLS compiladas en el binario | MASVS-NETWORK-1 |
| DEP-011 (H-11) | Release firmado con clave de depuración si faltan secretos | MASVS-CODE / MASVS-RESILIENCE |
| DBG-001 | Sin pruebas en la capa Android | MASVS-CODE |
| DBG-002 | Error al borrar un feed descartado | MASVS-CODE |
