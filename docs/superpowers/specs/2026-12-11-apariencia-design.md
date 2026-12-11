# Apariencia — diseño (v0.3.0)

Fecha: 11/12/2026 · Estado: pendiente de aprobación

## Intención

El usuario quiere elegir cómo se ve EgTrans: claro u oscuro, el material de los
paneles y los colores. Hoy la app tiene un solo aspecto fijo, el tema «Aurora»
(oscuro, neón, cristal esmerilado).

## Qué se construye

Una pantalla **Ajustes → Apariencia** con vista previa en vivo y tres opciones:

| Opción | Valores |
|---|---|
| Modo | Oscuro · Claro · Como el sistema (por defecto) |
| Estilo | Sólido · Vidrio · Desenfocado (por defecto, el actual) · Cristal · Transparente |
| Paleta | Noche (por defecto, la actual) · Océano · Bosque · Atardecer · Personalizada |

Estilos (afectan a tarjetas, barra de pestañas flotante y filas de las listas):

- **Sólido**: paneles opacos. El más legible y el que menos batería gasta.
- **Vidrio**: paneles translúcidos tintados, sin desenfoque.
- **Desenfocado**: cristal esmerilado con el fondo borroso (Haze), como ahora.
- **Cristal**: desenfocado con borde brillante y reflejo de luz.
- **Transparente**: casi sin panel, solo contorno y texto sobre el fondo.

Paletas: cada una define el fondo (luces de colores) y los colores de acento en
claro y en oscuro. **Personalizada**: el usuario elige un color principal en un
selector y la app deriva el resto de tonos (esquema de Material 3 a partir de
ese color).

## Decisiones del usuario

- Las cinco opciones de estilo, las paletas y los tres modos, como arriba.
- «Desagrado» se interpreta como «Desenfocado» (propuesta mostrada al usuario).
- **Android 14 como versión mínima** (`minSdk` 34): todos los estilos se ven
  igual en todos los móviles, con desenfoque real y sin la versión simplificada
  para Android 8–11. Los móviles con Android 8–13 se quedan en la v0.2.1.

## Objetivos y límites

- Objetivo: cambiar el aspecto sin reiniciar la app; se guarda entre sesiones.
- No objetivo: cambiar tipografías, tamaños ni la disposición de las pantallas.
- Anti-objetivo: que algún estilo haga ilegible el texto. Todos deben cumplir
  contraste WCAG AA (4,5:1 para texto normal) sobre su fondo, en claro y oscuro,
  y los colores de puntualidad (a tiempo, retraso, cancelado) deben seguir
  distinguiéndose.

## Enfoques considerados

1. **Un tema con tokens** (elegido, decisión de Claude): un `AppearanceSettings`
   en DataStore y un `CompositionLocal` con los tokens del estilo (opacidad,
   desenfoque, borde, brillo) además del `ColorScheme`. Los componentes de
   `Glass.kt` leen los tokens en vez de valores fijos. Cambios localizados.
2. Un tema completo por combinación: 5 × 5 × 2 variantes, demasiadas para
   mantener.
3. Dynamic color de Android (Material You) en lugar de paletas propias: no da
   las paletas pedidas; podría añadirse luego como paleta «Del sistema».

## Lo que decide quien lo construya

Valores exactos de colores de cada paleta, forma del selector de color, y cómo
se ve la vista previa, siempre dentro del contraste exigido.
