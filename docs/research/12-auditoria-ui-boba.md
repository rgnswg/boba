# 12 - Auditoria de UI de BOBA

Esta ficha junta todo lo anterior en una lista de hallazgos verificables contra el codigo del
cliente al **2026-12-29**. No es una critica general: cada fila apunta a un archivo y linea,
una referencia (XAG, WCAG, GAG, NN/g o ley de UX) y una prioridad. El objetivo es que se pueda
convertir en issues o PRs chicos sin volver a investigar.

El alcance es la UI del cliente (`crates/boba-client/src`): menus, HUD, ajustes,
localizacion y feedback. Quedan fuera el balance, los kits, la red y el servidor salvo cuando
su dato falta para mostrar algo en la interfaz.

---

## 1. Resumen ejecutivo

- **La base visual es solida**: paleta piedra/bronce/pergamino coherente, fuentes con mipmaps
  y filtro trilineal, HUD centrado abajo con el centro despejado, tooltips de pergamino,
  health bars con escudo y dano remanente, death recap con tips, remapeo completo de teclado,
  volumenes separados y escala de UI.
- **La deuda principal es de interaccion**: todos los menus son solo mouse, no existe foco de
  teclado ni estado disabled, Esc no sale de Browser/HostSetup, y hay controles de host que
  parecen activos para invitados.
- **La segunda deuda es de confianza y recuperacion**: errores en una linea sin wrap, fallback
  silencioso de puerto, `settings.save()` que ignora fallos, ruta de config relativa al CWD,
  conflictos de teclas que borran bindings sin avisar y `RESET DEFAULTS` con alcance enganoso.
- **La tercera es legibilidad y accesibilidad**: dos grises por debajo de 4.5:1, textos del HUD
  que pueden quedar en ~9 px a UI 75% en 720p, estados comunicados solo por color y ausencia
  de opciones de alto contraste, daltonismo, subtitulos y reducir flashes.
- **La cuarta es localizacion y onboarding**: varios strings visibles hardcodeados en ingles,
  glifos faltantes para puntuacion tipografica y cero explicacion inicial del objetivo del
  juego.

Nada de esto requiere cambiar de framework ni tocar la simulacion. La mayoria son cambios
chicos y localizados en `screens.rs`, `settings.rs`, `ui.rs`, `main.rs` y `i18n/`.

---

## 2. Lo que ya esta bien (no romper)

| Activo | Donde | Por que importa |
|---|---|---|
| Tema visual propio (piedra, bronce, pergamino, oro) | `screens.rs:22-26`, `ui.rs` | Da identidad y coherencia entre Home, Lobby, HUD y Outcome (Sakurai, *Menus Define Your World*) |
| HUD abajo y centro libre | `ui.rs:352+` | Respeta la primera lectura de la pelea (Three Reads; GMTK HUDs) |
| Barras con escudo, trailing HP, mana y segmentos de campeon | `ui.rs:124-350` | Buena legibilidad de combate; el escudo ya usa forma ademas de color |
| Tooltip de pergamino con `Hold [Shift]` | `ui.rs:767`, `875` | Divulgacion progresiva real y contraste alto (10.58:1 / 5.96:1) |
| Pips de calor de torreta | `ui.rs:193-214` | Cantidad + color: sobrevive a daltonismo |
| Death recap con tips por causa de muerte | `ui.rs:1129-1300` | Convierte la muerte en aprendizaje (doc 05, doc 06) |
| Remapeo de 12 acciones y cast mode por slot | `settings.rs:140-180`, `screens.rs:1445-1600` | Base de accesibilidad de entrada ya ganada |
| Volumenes separados + `--mute` + `--screenshot` | `settings.rs`, `main.rs` | Facilita tests deterministas y respeto al jugador |
| Escala de UI, minimapa, cursor y lado del minimapa | `settings.rs:394-401`, `610-630` | Personalizacion por necesidad real |
| `Locale` con struct compile-time en EN/ES | `i18n/en.rs`, `i18n/es.rs` | El compilador impide que falte una clave entre idiomas |
| `draw_leave_confirm` y `SetExitKey(KEY_NULL)` | `screens.rs:2309`, `main.rs:397` | Ya hay un patron de confirmacion y control de cierre accidental |
| Validacion de nombre/puerto en servidor y cliente de red | `boba-server`, `boba-net` | La UI solo necesita mostrar el motivo, no inventar reglas |

---

## 3. Auditoria priorizada

Escala de **riesgo** (impacto si no se arregla): Alto / Medio / Bajo.
Escala de **esfuerzo**: S (< 1 h), M (medio dia), L (1-2 dias o mas).

### A. Navegacion, foco y estados de control

| ID | Hallazgo | Codigo | Referencia | Riesgo | Esfuerzo | Prioridad |
|---|---|---|---|---|---|---|
| UI-01 | **Menus 100% mouse-only**: ningun boton, tab, slider o toggle se alcanza o activa con teclado; solo campos de texto y captura de keybinds usan teclado | `screens.rs:628, 1158, 1852, 2185, 2257, 2313, 2361, 2474`; `main.rs:678-680, 872-888` | XAG 112, 113; WCAG 2.1.1, 2.4.7; GAG Motor | Alto | L | **P0** |
| UI-02 | **Esc no vuelve** en `ServerBrowser` ni `HostSetup`; solo cierra Ajustes en Home | `main.rs:678-680`; `screens.rs:763, 1038` | XAG 112 (persistent way back); NN/g heuristica 3 | Alto | S | **P0** |
| UI-03 | **Sin foco visible**: no hay estado focused; el unico foco es el caret/borde de campos de texto | `screens.rs:577-615` | XAG 113; WCAG 2.4.7, 2.4.11 | Alto | M | **P0** |
| UI-04 | **Falsa affordance en Lobby**: botones de host (bots, champ swap, team swap) se dibujan activos con hover para invitados, pero `host_clicked = clicked && settings_host` hace que el click no haga nada | `screens.rs:1962-1975` | Norman (affordances/signifiers); XAG 115; NN/g heuristicas 4 y 5 | Medio | S | **P0** |
| UI-05 | **Botones sin pressed ni disabled**: `draw_button` solo tiene normal/hover; se dispara en mouse down, no en mouse up; no existe estilo disabled reutilizable | `screens.rs:577-615` | XAG 113; NN/g microinteracciones; Swink, *Game Feel* | Medio | S-M | **P1** |
| UI-06 | **Quit inmediato** desde Home, sin confirmacion (y `SetExitKey(KEY_NULL)` deja el boton como unica salida) | `main.rs:397, 673` | NN/g confirmaciones (2018); XAG 115 | Medio | S | **P1** |
| UI-07 | **Leave inmediato en Lobby**: salir como host con invitados o durante countdown disuelve la sala sin aviso | `screens.rs:1884-1886` | NN/g confirmaciones; XAG 115 | Medio | S | **P1** |
| UI-08 | **Outcome solo mouse**: el boton de volver no acepta Enter/Esc y es el ultimo momento de la sesion | `screens.rs:2474, 2509-2519` | Peak-End; XAG 112; WCAG 2.1.1 | Bajo-Medio | S | **P1** |
| UI-09 | **Home sin jerarquia**: cinco acciones compiten con colores distintos, sin subtitulo ni ruta recomendada (Jugar/Hostear/Sandbox) | `screens.rs:758-793` | Hick/Choice Overload; Nielsen divulgacion progresiva (2006) | Medio | S | **P1** |
| UI-10 | **Toggles rectangulares** con estado solo por texto/color; no hay forma de switch/checkbox | `screens.rs:1578`, `1965-1975` | XAG 102/103; GAG Vision | Bajo-Medio | S-M | **P2** |
| UI-11 | **Objetivos chicos**: chips de recientes ~26 px de alto y botones de 28-30 px; por debajo del objetivo comodo de 32-40 px | `screens.rs` (browser chips, keybind 96x28, Join 86x30) | WCAG 2.5.8 (24x24 minimo); Fitts (NN/g 2022) | Bajo | S | **P2** |
| UI-12 | **Sin gamepad**: no hay uso de `IsGamepad*`; aceptable para PC, pero el modelo de foco por indice deja la puerta abierta | cliente completo | XAG 107/112; GAG Motor | Bajo | L | **P3** |

### B. Prevencion de errores, persistencia y recuperacion

| ID | Hallazgo | Codigo | Referencia | Riesgo | Esfuerzo | Prioridad |
|---|---|---|---|---|---|---|
| UI-13 | **Puerto con fallback silencioso**: `parse::<u16>().unwrap_or(DEFAULT_PORT)`; texto invalido, 0 o >65535 usa 7778 sin avisar | `screens.rs:1124` | NN/g errores (2023); XAG 115; WCAG 3.3.1/3.3.3 | Medio | S | **P0** |
| UI-14 | **IP/puerto sin validacion inline** (`parse_host_port` usa `unwrap_or(DEFAULT_PORT)`); un fallo de conexion vuelve a Home y puede perder lo escrito | `main.rs:301-304, 727-728`; `screens.rs:740-760` | XAG 115; WCAG 3.3.1, 3.3.3; NN/g errores | Medio | S-M | **P1** |
| UI-15 | **Errores en una sola linea centrada** (13.5-14.5 px) sin wrap; en ES o con IP larga pueden desbordar | `screens.rs:785-797, 976-979, 1102-1105` | NN/g errores (ubicacion + claro); XAG 115 | Medio | S | **P1** |
| UI-16 | **Reset enganoso**: `RESET DEFAULTS` solo existe en Controls y solo resetea `keys` + `cast_modes`; no toca UI, audio, graficos ni gameplay; sin confirmacion ni undo | `screens.rs:1808-1814` | Nielsen defaults (2005); XAG 115; NN/g confirmaciones | Medio | S | **P1** |
| UI-17 | **`settings.save()` ignora errores** (`let _ = fs::write(...)`) y no hay feedback de guardado | `settings.rs:557-558` | NN/g errores; `AGENTS.md` calidad | Medio | S | **P1** |
| UI-18 | **`boba_settings.cfg` relativo al CWD**: lanzar desde otro directorio crea/lee otro archivo y "pierde" los ajustes | `settings.rs:427-429` | Consistencia; soporte al jugador | Medio | S-M | **P2** |
| UI-19 | **Conflicto de keybind borra el binding anterior en silencio** | `settings.rs:246-254` | Nielsen heuristica 5; XAG 115 | Medio | S | **P1** |
| UI-20 | **Politica de guardado ambigua**: algunos cambios disparan `should_save` al vuelo y otros dependen de `SAVE & CLOSE`; Esc cierra sin llamar a `save()` | `screens.rs:1806-1830`; `main.rs:678-680, 697-700` | XAG 115/113; Nielsen defaults | Medio | S | **P1** |
| UI-21 | **Browser LAN muestra solo 5 servidores** (`take(5)`) sin scroll ni paginacion | `screens.rs:861` | NN/g heuristica 7; Krug | Medio | M | **P2** |
| UI-22 | **Escaneo LAN estatico y estado vacio debil**: etiqueta fija "Scanning..." sin spinner, contador, hora ni botones en el estado vacio | `screens.rs:815-822, 852-858` | Nielsen response times (1993) / Doherty; XAG 112 | Bajo-Medio | S | **P2** |
| UI-23 | **Conexion sin timeout, progreso ni cancelar explicito**: header "Connecting to ..." sin tiempo ni boton Cancelar propio; al fallar vuelve a Home con error | `screens.rs:1867-1868`; `main.rs:727-728, 1380` | Nielsen 1 s/10 s; XAG 115/116 | Medio | M | **P2** |
| UI-24 | **Sin Ajustes en Lobby**: para cambiar volumen/UI scale hay que abandonar la sala | `screens.rs:1838+` | Nielsen flexibilidad; XAG 112 | Bajo-Medio | S | **P2** |
| UI-25 | **Desconexion en partida sin modal claro** (solo `status_error` de vuelta en Home; no se muestra donde el jugador mira) | `main.rs:1380` | XAG 115; NN/g errores | Medio | S-M | **P2** |
| UI-26 | **Ajustes no navegables con teclado** salvo campos/keybinds; sliders solo drag; sin tooltips de ayuda por control | `screens.rs:514-575, 1149-1830` | XAG 112/113; WCAG 2.1.1 | Medio | M | **P1** |

### C. HUD, legibilidad, color y timers

| ID | Hallazgo | Codigo | Referencia | Riesgo | Esfuerzo | Prioridad |
|---|---|---|---|---|---|---|
| UI-27 | **Dos grises fallan contraste AA**: `112,106,98` = 3.10:1 sobre `STONE_BG` y 3.46:1 sobre `STONE_INNER` (slot vacio, faint); `138,132,124` = 4.47:1 sobre `STONE_BG` (hechizo no listo) | `screens.rs:2042`; `ui.rs:662` | XAG 102; WCAG 1.4.3 (4.5:1) | Medio | S | **P0** |
| UI-28 | **Textos del HUD por debajo de 12 px efectivos** a UI 75% en 720p: titulo 12*0.75 = 9 px, stats 13.5*0.75 = 10.1 px, teclas 15.5*0.75 = 11.6 px; modal de ajustes a `s=0.72` deja notas en 9.4 px | `ui.rs:433-434, 505-519, 635-690`; `screens.rs:1161` | XAG 101; WCAG 1.4.4; Butterick | Medio | S-M | **P0** |
| UI-29 | **Estados solo por color**: gema de ulti verde/gris; estados attack-move/TCO/arbusto diferenciados principalmente por color; equipos solo por color de barra | `ui.rs:250-262, 515-519, 1015-1030` | XAG 102/103; WCAG 1.4.1; GAG Vision | Medio | S-M | **P1** |
| UI-30 | **Timers fuera de la UI**: reliquia solo se dibuja cuando esta activa (sin cuenta regresiva); oleada no viaja en snapshot; inhibidor sin countdown; `Reinforced Armor` solo `[FORT]` sin explicacion | `minimap.rs:255-256`; `ui.rs:216`; `boba-protocol`, `boba-sim` | Nielsen recognition; LoL 2024 / Dota 7.38-7.40; doc 05 | Medio | S (reliquia) / M (protocolo) | **P1** |
| UI-31 | **Strings EN hardcodeados**: `NEXT`, `Toggle`/`Hold`, `BOBA 3v3 ARAM`, `Lumbridge Bridge`, `[FORT]`, `K/D`, `ON`/`OFF`, `DEATH RECAP [+]/(...)`, `AD/AP/... total`, `CC`, `(+AI)`, `SMART/IND/CLICK` (Q: SMART) | `screens.rs:174, 1038, 1449, 1578, 1866, 897`; `ui.rs:216, 386-393, 1157, 1194, 1221`; `settings.rs:68-70` | `AGENTS.md` i18n; XAG 101 | Medio | S | **P0** |
| UI-32 | **Glifos faltantes**: no se cargan `0x2026` (…), comillas tipograficas `0x2018/19/1C/1D`, flechas; un traductor puede introducir tofu | `ffi.rs:702-715` | XAG 101 (full glyph coverage); Butterick | Bajo | S | **P1** |
| UI-33 | **Death recap poco descubrible** y cabeceras hardcodeadas; primera muerte no lo presenta | `ui.rs:1129-1230` | Peak-End; doc 05 | Bajo-Medio | S | **P2** |
| UI-34 | **Tooltips y ping wheel dependen de mouse**; sin foco de teclado; revisar solape del panel de surrender con el banner y confirmar iconos/etiquetas de los 4 pings | `ui.rs:875, 1055, 1312-1390`; `screens.rs:2242` | XAG 112/113; Fitts; doc 05 | Bajo-Medio | M | **P2** |
| UI-35 | **Ruido en el HUD**: FPS/ping/K/D con 16 px en esquina, stats permanentes y titulo compiten con vida/mana/cooldowns | `ui.rs:379-397, 505-512` | Three Reads (Gage); GMTK HUDs | Bajo | S | **P2** |
| UI-36 | **Sin opciones de accesibilidad visual/auditiva**: no hay alto contraste, daltonismo, tamano de texto independiente, ocultar elementos del HUD, reducir flashes (`uHitFlash` a 0.72) ni subtitulos de cues | `settings.rs` (`GameSettings`); `shader.rs:135, 199`; `rig.rs:155, 224, 563` | XAG 101/102/103/104/117/118; WCAG 2.2.2, 2.3.1; GAG | Medio | M | **P1** |
| UI-37 | **Rueda de ping / anuncios sin texto persistente** para jugadores sordos o con `--mute` | `ui.rs:1333`; `audio.rs` | XAG 104; GAG Hearing | Bajo-Medio | S-M | **P2** |

### D. Onboarding, idioma y pruebas

| ID | Hallazgo | Codigo | Referencia | Riesgo | Esfuerzo | Prioridad |
|---|---|---|---|---|---|---|
| UI-38 | **Sin onboarding de primer arranque**: no se explica objetivo (nexo, sin oro/items/niveles), controles basicos ni diferencia entre Sandbox, LAN y Host | `main.rs`, `screens.rs` | Hodent (GDC 2016); Extra Credits; TLOU (GDC 2014) | Medio | S-M | **P1** |
| UI-39 | **Sandbox sin tips progresivos**: bots de practica existen (F2) pero no hay recordatorio de controles ni tips gatillados por evento | `ui.rs`, `main.rs` | Hodent (repeticion espaciada/pinning); doc 06 | Medio | S-M | **P2** |
| UI-40 | **Idioma por defecto EN** sin detectar locale del SO en primer arranque; selector cicla con 2 idiomas pero nombres largos pueden no entrar en 136 px | `i18n/mod.rs:11-13`; `screens.rs:646-676` | i18n; Krug | Bajo | S | **P2** |
| UI-41 | **Sin pantalla de ayuda/guia rapida**: controles y tooltips existen, pero no hay un lugar unico desde pausa/Home | `screens.rs`, `ui.rs` | XAG 121; GAG General | Bajo-Medio | S-M | **P2** |
| UI-42 | **Sin test de glifos i18n ni de strings vacios**; el struct compile-time cubre claves, pero no caracteres ni longitudes | `i18n/`, `ffi.rs` | XAG 101; doc 11 | Bajo | S | **P2** |
| UI-43 | **Sin protocolo de playtest/QA de UI documentado en el repo**; las capturas `--screenshot` no tienen casos fijos de UI | `docs/research`, scripts | Gould & Lewis (1985); Isbister/Hodent | Bajo | S | **P2** |

---

## 4. Matriz riesgo x esfuerzo

```
                 Esfuerzo S                Esfuerzo M                 Esfuerzo L
Riesgo Alto      UI-02, UI-03(parcial)     UI-01, UI-03, UI-26        UI-01 (foco completo)
                 UI-04, UI-13, UI-27,      UI-36
                 UI-28, UI-31
Riesgo Medio     UI-05, UI-06, UI-07,      UI-15(parcial), UI-18,     UI-12 (mando)
                 UI-08, UI-09, UI-14,      UI-21, UI-23, UI-29,
                 UI-16, UI-17, UI-19,      UI-30 (protocolo),
                 UI-20, UI-26(parcial),    UI-36 (completo)
                 UI-29, UI-30(reliquia)
Riesgo Bajo      UI-10, UI-11, UI-22,      UI-33, UI-34, UI-37,       -
                 UI-24, UI-25, UI-32,      UI-38, UI-39, UI-41
                 UI-35, UI-40, UI-42,
                 UI-43
```

Regla practica: todo lo que este en la esquina superior izquierda (riesgo alto/medio con
esfuerzo S) deberia entrar antes que cualquier feature nueva de UI. Lo de esfuerzo L se
planifica como fase con tests y capturas.

---

## 5. Plan por fases

### Fase 0 - Higiene (1 dia, sin diseño nuevo)

Objetivo: sacar las fallas que se ven en una demo de 5 minutos.

1. **UI-31**: mover todos los strings hardcodeados a `Locale` (EN/ES) y recompilar.
2. **UI-27**: subir `faint` a `154,146,128` y `muted` a `170,162,148` en todos los usos.
3. **UI-13**: validar puerto inline (1-65535), deshabilitar `Create Lobby` si es invalido y
   eliminar el `unwrap_or(DEFAULT_PORT)` silencioso.
4. **UI-02**: Esc = Back en `ServerBrowser` y `HostSetup` (misma accion que el boton Back).
5. **UI-04**: deshabilitar/ocultar controles de host para invitados (o chip read-only con
   candado). Sacar el hover y el click.
6. **UI-17**: `save()` devuelve `Result`; el modal muestra error si falla la escritura.
7. **UI-32**: agregar `0x2026`, comillas tipograficas y flechas al set de glifos.
8. **UI-08**: Enter/Esc en Outcome.
9. **UI-28**: piso de 12 px efectivos en titulo/stats/teclas del HUD y notas de ajustes.

Validacion: `cargo test --workspace` y `cargo build --release --workspace` sin warnings;
capturas `--screenshot` de Home, Lobby, Ajustes, HUD y Outcome en 1280x720 y 1920x1080; prueba
manual en ES.

### Fase 1 - Teclado y foco (2-3 dias, el mayor retorno)

Objetivo: toda la UI se puede operar sin mouse.

1. **UI-01/UI-03/UI-26**: modelo de foco por pantalla (`focus_idx`, lista ordenada de
   elementos), `ButtonState { Normal, Hover, Pressed, Focused, Disabled }` y foco visible
   XAG 113 (borde `GOLD_TEXT` 2 px + fondo + texto + indicador lateral).
2. **Navegacion**: flechas/WASD mueven foco con wrapping; Enter/Espacio activan; Esc
   vuelve/cancela; Tab/Shift+Tab recorre campos de Ajustes; Tab en partida sigue siendo
   scoreboard.
3. **Modales**: foco inicial seguro (Cancelar en confirmar, Resume en pausa, cerrar en
   ajustes, accion primaria en Outcome); foco atrapado mientras el modal esta abierto.
4. **Sliders**: flechas +/-5, Home/End; foco visible.
5. **UI-05/UI-10**: pressed real (offset/fondo) y toggles con forma de switch; estilo
   disabled real.
6. **UI-06/UI-07**: confirmaciones de Quit y de Leave de host con etiqueta especifica y foco
   inicial en Cancelar.
7. **UI-19/UI-20**: conflicto de keybind avisado; politica unica de guardado (autosave +
   "Guardado" o guardar siempre al cerrar/Esc) y reset por pestana + reset global con
   confirmacion.

Validacion: prueba "solo teclado" completa (ver doc 11, seccion 8); capturas de foco en cada
pantalla; tests unitarios de navegacion de foco si se extrae a funcion pura.

### Fase 2 - Confianza y recuperacion (1-2 dias)

1. **UI-14/UI-15/UI-25**: errores inline con wrap, icono y accion ("Reintentar"); conservar
   IP escrita; modal de desconexion en partida/lobby.
2. **UI-21/UI-22/UI-23**: browser con estados Scanning/Done/Error, spinner barato (sin allocs),
   scroll/paginacion si hay mas de 5 servidores, estado vacio con botones; conexion con
   tiempo transcurrido + Cancelar/Reintentar.
3. **UI-18**: ruta de config estable y documentada; test de `config_path` y de parseo.
4. **UI-24**: boton de Ajustes en header de Lobby que abre el mismo modal.
5. **UI-16**: reset con alcance claro y confirmacion (ya cubierto en Fase 1, se cierra aca).

Validacion: simular red lenta/caida, archivo de config de solo lectura, 6+ servidores LAN
mocks, puerto invalido, nombre vacio; tests de `GameSettings` para valores fuera de rango.

### Fase 3 - HUD, color y timers (2-3 dias)

1. **UI-30**: reliquia en minimapa con anillo de progreso y timer derivado de `cooldown_ds`
   (sin tocar protocolo); anuncio "Reliquia lista en X s"; inhibidor con countdown; evaluar
   `wave_timer_ds`/`wave_number` en snapshot (2 bytes) con test de tamano < 1200 y filtro de
   equipo.
2. **UI-29**: gema de ulti llena/vacia + numero; estados como chips con icono/texto; marcas de
   equipo en barras; `Reinforced` con icono y tooltip.
3. **UI-35**: reducir ruido del HUD (mover stats a segunda linea/tooltip, bajar peso de
   FPS/ping/K-D, mantener TAB scoreboard).
4. **UI-33/UI-34**: recap descubrible en primera muerte, cabeceras en locale, tooltips y ping
   wheel con foco de teclado, revisar solape de surrender con banner.
5. **UI-31** (resto): terminar de localizar cualquier string nuevo.

Validacion: capturas con 6 campeones y oleada completa; simulador de daltonismo; captura a
UI 75/100/160 en 720p/1080p; medir que ningun texto informativo baje de 12 px efectivos.

### Fase 4 - Accesibilidad y onboarding (2-3 dias)

1. **UI-36**: pestana/subseccion de Accesibilidad con alto contraste, paleta daltonica,
   tamano de texto del HUD independiente, visibilidad/opacidad de elementos, reducir flashes
   (`uHitFlash` y pulsos), subtitulos de cues.
2. **UI-37**: subtitulos breves para pings, reliquia, torreta y anuncios; respetar `--mute`.
3. **UI-38/UI-39**: modal de primer arranque de 3 tarjetas (saltable) y tips progresivos en
   sandbox (max 3 items, gatillados por evento); tip unico en carga.
4. **UI-40/UI-41/UI-42**: detectar locale del SO si no hay config; pantalla "Guia rapida" desde
   pausa/Home; test de glifos y de strings no vacios; pseudo-localizacion en capturas.
5. **UI-43**: checklist de playtest y casos de captura versionados en docs (no en el binario).

Validacion: prueba sin audio, prueba en escala de grises/daltonismo, prueba con ES +30%,
prueba con 3-5 personas nuevas usando las preguntas de Hodent (doc 11).

### Fase 5 - Opcional / largo plazo

- **UI-12**: mando (Raylib gamepad) mapeado al mismo `focus_idx`.
- **UI-11**: revisar objetivos tactiles finos y tamanos de chips en todas las resoluciones.
- Animaciones de transicion de 120-180 ms con opcion de reducir movimiento (si el presupuesto
  de render lo permite; sin allocs).

---

## 6. Presupuesto y guardrails tecnicos

Toda implementacion debe respetar `AGENTS.md`:

- **Sin allocs en el hot path**: los cambios de HUD no deben agregar `String`/`Vec` por frame
  en combate. Para textos dinamicos (timers, anuncios) usar buffers reutilizados o
  `format!` acotado fuera de bucles criticos y medir con el test de presupuesto existente.
- **Sin tocar `boba-sim`** salvo que se agregue un dato al snapshot; en ese caso:
  `WorldSnapshot` sigue < 1200 bytes, solo datos no ocultos, y test de tamano + filtro de
  equipo.
- **Render**: un solo `draw_button` extendido como wrapper compat con las llamadas actuales;
  no duplicar bucles de dibujo; el foco se dibuja con las mismas primitivas 2D.
- **Audio**: reutilizar `SfxId` existentes; nuevos sonidos sintetizados en `audio.rs` (< 100
  lineas, sin assets); respetar `--mute`, `--screenshot` y volumen de UI.
- **i18n**: toda clave nueva va en `en.rs` y `es.rs` con el mismo nombre de campo; no
  concatenar frases; no `.to_uppercase()` en runtime.
- **Tests**: cada bug de UI que se pueda modelar como funcion pura (validacion de puerto,
  navegacion de foco, parseo de settings, glifos, formateo de timers) lleva test unitario.
  `cargo test --workspace` y `cargo build --release --workspace` con 0 warnings.
- **Capturas**: guardar capturas de `--screenshot` en la carpeta temporal, no en el repo; usar
  la misma escena para comparar antes/despues (doc 11, seccion 8).

---

## 7. Criterios de aceptacion (definicion de "UI sana")

Un PR de UI se puede aceptar cuando:

1. Se puede completar el flujo feliz y el flujo de error solo con teclado, con foco visible.
2. Esc siempre tiene una salida coherente (volver, cerrar modal o cancelar), nunca deja
   atrapado.
3. Ningun boton parece activo si no lo es; todos los estados (hover/pressed/focused/disabled)
   se ven.
4. Las acciones costosas piden confirmacion con etiqueta especifica; las reversibles no.
5. Todo error de validacion aparece junto al campo, en lenguaje llano, con wrap y con una
   salida (reintentar/corregir/cancelar).
6. Ningun texto informativo baja de 4.5:1 ni de 12 px efectivos a UI 75% en 720p; tooltips y
   textos de lectura apuntan a 15-18 px.
7. Las capturas en escala de grises siguen distinguiendo equipo, vida/escudo, ulti lista,
   estados y reliquia.
8. Todos los textos visibles salen de `Locale`; ES entra en 1280x720 y 1920x1080 a 75/100/160%.
9. `--mute` y `--screenshot` no rompen nada y permiten entender todo.
10. `cargo test --workspace` y `cargo build --release --workspace` sin warnings.

---

## 8. Supuestos y limites de esta auditoria

- **Fecha del codigo**: los numeros de linea corresponden al cliente al 2026-12-29; pueden
  moverse con cambios en curso (el repo tiene trabajo sin commitear en campeones/kits, ajeno a
  estos docs).
- **Sin hardware ni tests con personas**: no se corrio el juego para esta auditoria; las
  conclusiones de contraste y tamanos se calcularon desde las constantes del codigo y las
  reglas de XAG 101/102 y WCAG 2.2. Las conclusiones de usabilidad se basan en los criterios
  citados y en la lectura del flujo.
- **Alcance PC**: BOBA no apunta a consola; las referencias a gamepad y lector de pantalla
  se marcan como opcionales/largo plazo.
- **Metodologia de investigacion**: las fuentes estan en [`FUENTES-ui.md`](FUENTES-ui.md) y
  los principios generales en [`08-principios-ui-ux-para-juegos.md`](08-principios-ui-ux-para-juegos.md);
  los detalles de HUD, menus y accesibilidad en los docs 09, 10 y 11.

---

## Fuentes

- Las fuentes detalladas, con URLs verificadas, estan en [`FUENTES-ui.md`](FUENTES-ui.md).
- Referencias directas de esta auditoria:
  - Xbox Accessibility Guidelines 101, 102, 103, 104, 107, 112, 113, 115, 116, 117, 118, 121,
    123: <https://learn.microsoft.com/en-us/gaming/accessibility/guidelines>
  - W3C, *WCAG 2.2 Quick Reference*: <https://www.w3.org/WAI/WCAG22/quickref/>
  - Game Accessibility Guidelines, lista completa: <https://gameaccessibilityguidelines.com/full-list/>
  - NN/g (Kendrick 2019; Nielsen 1993, 2005, 2006, 2018; Whitenton 2013; Budiu 2022, 2024;
    Moran 2024; Neusesser/Sunwall 2023; Gordon 2020; Kendrick 2018):
    <https://www.nngroup.com/articles/>
  - Jon Yablonski, *Laws of UX*: <https://lawsofux.com/>
  - Celia Hodent, *The Gamer's Brain* (2017) y *The Psychology of Video Games* (2020).
  - Documentos internos: [`05-claridad-legibilidad-feedback.md`](05-claridad-legibilidad-feedback.md),
    [`06-bots-practica-y-onboarding.md`](06-bots-practica-y-onboarding.md),
    [`08-principios-ui-ux-para-juegos.md`](08-principios-ui-ux-para-juegos.md),
    [`09-hud-legibilidad-en-combate.md`](09-hud-legibilidad-en-combate.md),
    [`10-menus-navegacion-y-flujos.md`](10-menus-navegacion-y-flujos.md),
    [`11-onboarding-accesibilidad-localizacion.md`](11-onboarding-accesibilidad-localizacion.md).
