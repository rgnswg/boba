# 11 - Onboarding, accesibilidad y localizacion

Un juego chico y sin economia como BOBA vive o muere por cuan rapido entiende el jugador
*que es*, *como se usa* y *por que importa*. Este documento cubre las tres capas que
hacen que la interfaz sea aprendible y usable por la mayor cantidad de gente posible:

1. **Onboarding**: ensenar sin abrumar (Celia Hodent, GDC 2016; The Last of Us; GAG).
2. **Accesibilidad**: texto, contraste, color, entrada, movimiento y tiempo (GAG, XAG,
   WCAG 2.2 AA).
3. **Localizacion**: que el texto en ES/EN (y futuros idiomas) quepa, se lea y este en el
   `Locale` correcto.

Es el complemento de interfaz del doc 06 (bots, sandbox y primeros pasos); aquel cubre el
diseño de la practica, este cubre la UI que la hace posible.

---

## 1. Onboarding: la mente del jugador

**Que hacen los grandes**: Celia Hodent (The Gamer's Brain; GDC 2016, *The Gamer's Brain,
Part 2: UX of Onboarding and Player Engagement*) resume el onboarding como un problema de
atencion, memoria y motivacion:

- **Memoria de trabajo**: ~5 +/- 2 elementos en juego; en modo aprendizaje, **maximo 3
  items** a la vez.
- **Affordances y signifiers**: el objeto tiene que sugerir como se usa (affordance) y la
  interfaz tiene que mostrar una pista visible de esa accion (signifier). Sus tipos:
  fisica, cognitiva, sensorial y funcional.
- **Evitar falsas affordances**: su ejemplo de Fortnite es un hacha/pico que parece
  herramienta de recoleccion pero no lo es; el jugador aprende una regla equivocada.
- **Aprender haciendo** (learning by doing): el tutorial da una accion, no una pared de
  texto; ensenar en el contexto en que se usa.
- **No castigar durante el onboarding**: el error del tutorial no debe frustrar; mejor
  repetir o corregir sin costo.
- **Repeticion espaciada y variacion de contexto**: el mismo concepto se reencuentra mas
  tarde en otra situacion, no todo junto al principio.
- **Pinning**: si hay que recordar algo, fijarlo en pantalla (HUD/recordatorio) en vez de
  pedir memoria.
- **Motivacion**: competencia (mejorar), autonomia (elegir) y relacion (con otros), los
  tres basicos de la autodeterminacion.
- **Preguntas de test UX**: "que es esto?", "como se usa?", "por que es importante?".

The Last of Us (Elisabetta Silli, GDC 2014) y Extra Credits (*Tutorials 101*) muestran el
mismo principio desde el diseño de niveles: ensenar una mecanica a la vez, en un espacio
seguro, con permiso de fallar. Koster (*A Theory of Fun*) agrega el porque: la diversion
viene de aprender el patron.

**Estado actual de BOBA**:
- No existe un tutorial guiado ni un "primer arranque" que explique el objetivo del modo
  (destruir el nexo, sin oro/items/niveles). El jugador nuevo cae en Home con cinco
  botones.
- **Fortalezas**: sandbox offline con bots de sparring (`F2` los activa/desactiva) y
  `--sandbox` para entrar directo; tooltips de pergamino en el HUD con pasiva y Q/W/E/R;
  guia de teclas en Ajustes > Controls; el lobby muestra nombre, pasiva y hechizos del
  campeon; el death recap explica que te mato con tips por causa.
- El HUD muestra las teclas en cada slot; el banner de partida deja claro el marcador; los
  pings existen con rueda; el audio generativo da feedback (mumble por campeon, impactos,
  torreta caliente) pero no hay subtitulos.
- La pestana de ayuda/keybinds solo es accesible desde Ajustes, no desde la pausa como
  vistazo rapido (aunque Ajustes si se abre desde la pausa, ver main.rs:872-888).
- El selector de idioma esta en Home (arriba a la derecha) y en Gameplay; el juego abre por
  defecto en `Language::En`.

**Aplicacion a BOBA**:
- **Primer arranque en 3 pasos (opcional, saltable)**: si no hay `boba_settings.cfg` (o si
  el jugador nunca jugo un sandbox), ofrecer un modal de 3 tarjetas como maximo:
  1. "Objetivo: destrui el Nexo enemigo. No hay oro, items ni niveles."
  2. "Q W E R: tus 4 habilidades. La pasiva es automatica."
  3. "Probar en Sandbox (offline) / Jugar en LAN / Hostear una sala."
  Boton `Saltar`; foco en la opcion recomendada. Sin pared de texto.
- **Sandbox como onboarding real**: al entrar por primera vez al sandbox, mostrar un
  recordatorio de 3 lineas en la esquina (no en el centro): "Click derecho: mover / atacar",
  "Q W E R: habilidades", "F2: bots de practica". Se puede cerrar y no vuelve a aparecer
  salvo que se active en Ajustes. Los bots ya existen; agregar 1-2 tips contextuales
  gatillados por evento (primera vez que moris, primera vez que matas, primera vez que
  entra una oleada) respeta la repeticion espaciada y no satura al inicio.
- **Carga de partida**: si hay pantalla de carga (o transicion al entrar), mostrar 1 tip
  por carga, maximo 3 palabras clave, centrado en el *por que* ("Los subditos bloquean el
  fuego de torreta: dejalos pasar primero"), no en una lista de controles.
- **HUD como pinning**: los timers de reliquia/oleada (doc 09) y el recordatorio de teclas
  (Q/W/E/R) ya estan fijados; sumar el recordatorio de F2 en sandbox y de Tab scoreboard
  en online.
- **Sin castigo en practica**: en sandbox, la muerte no deberia tener pantalla de derrota
  (o ser inmediatamente reversible con respawn); confirmar que el simulador ya tenga
  respawn infinito en local.
- **Evaluar con las 3 preguntas de Hodent** a 3-5 personas que nunca hayan jugado: mostrar
  una captura del lobby, del HUD y de Home, y preguntar "que es esto?", "como se usa?",
  "por que te importa?". Si dudan en Home o en la barra de habilidades, la UI fallo.

**Prioridad**: Alta (primer arranque + tips de sandbox; esfuerzo bajo/medio).

---

## 2. Affordances y signifiers en la UI de BOBA

**Que hacen los grandes**: cada elemento interactivo se ve interactivo antes de tocarlo:
botones con relieve/borde, toggles con perilla, sliders con pista y perilla, campos con
fondo hundido y caret, tarjetas con hover. XAG 113 pide que el foco sea "highly visible" y
que los dialogos muevan el foco al abrirse; GAG pide indicar claramente que elementos son
interactivos.

**Evidencia en BOBA**:
- **Bien**: los campos de texto tienen fondo oscuro y borde que cambia al foco
  (`field_border`); el slider tiene pista, relleno dorado y perilla que crece al arrastrar;
  las cartas de campeon tienen borde de seleccion `GOLD_TEXT` y hover; las pestanas de
  ajustes cambian de color; el cursor custom cambia por contexto.
- **Boton generico**: `draw_button` no tiene relieve ni estado pressed; el hover es solo
  borde + fondo + texto. Un boton y una etiqueta con fondo pueden parecer lo mismo.
- **Falsa affordance en lobby**: los botones de host se ven activos y con hover para
  invitados, pero no responden (`host_clicked`, screens.rs:1962).
- **Boton "NEXT"**: 78 px de ancho con texto `"NEXT"` no dice que rota el nombre del
  servidor; parece "siguiente paso" y confunde.
- **Tarjetas de campeon bloqueadas** en el picker: se oscurecen (alfa 140) pero el hover
  no cambia y no hay tooltip por carta; el texto `picker_locked` explica el global.
- **Toggles** (`On`/`Off`): el texto es claro, pero el control es un boton rectangular
  igual a los demas; con un switch o checkbox se gana reconocimiento inmediato sin leer.
- **Teclas en el HUD**: los slots muestran la tecla (`Q`, `W`, `E`, `R`) y el coste de
  mana; no muestran un icono de "presiona" pero el tooltip al hover explica. Para teclado,
  falta foco.

**Aplicacion a BOBA**:
- Diseñar 4 componentes base con estados completos (ver doc 10, seccion 3): boton, toggle,
  slider, campo de texto; documentar en comentarios de `screens.rs` y usar siempre esos.
- Toggles con forma de interruptor (track + perilla) y etiqueta de estado a la derecha;
  en gris cuando estan off y verde/azul cuando estan on, con texto `On`/`Off` localizado.
- Las tarjetas bloqueadas muestran un icono de candado y tooltip ("Solo se puede cambiar
  de campeon en base o si el host lo permite").
- Reemplazar `"NEXT"` por una etiqueta localizada con icono de dado o flecha circular
  ("Otro nombre" / "Siguiente nombre") y un tooltip "Rota entre nombres de sala
  predeterminados".
- En lobby, los controles de host para invitados pasan a chips read-only con candado (o
  se ocultan); ver doc 10.

**Prioridad**: Alta (toggles, host-only y NEXT; esfuerzo bajo).

---

## 3. Accesibilidad: marco y prioridades para BOBA

**Que hacen los grandes**: usan tres marcos complementarios:
- **GAG (Game Accessibility Guidelines)**: lista practica Basic/Intermediate/Advanced
  agrupada en Motor, Cognitive, Vision, Hearing y General.
- **XAG (Xbox Accessibility Guidelines)**: 20+ guias con criterios medibles (texto,
  contraste, subtitulos, input, navegacion, foco, errores, tiempo, movimiento,
  fotosensibilidad, salud mental).
- **WCAG 2.2 AA**: estandar web con criterios verificables que aplican bien a UI de PC
  (contraste, reflow, foco, tamano de objetivo, errores).

**Lo que BOBA ya cubre**:
- Contraste alto en la mayoria de textos de cuerpo (ver tabla en doc 09).
- Escalado de UI (75-160%), minimapa independiente (60-200%), lado del minimapa, tamano
  de cursor (55-160), modo de nombres de campeon.
- Remapeo de 12 acciones, modo de casteo por hechizo, `target_champs_only` toggle/hold,
  `lock_mouse`, `minimap_right_click_move`.
- Volumenes separados (master, SFX, UI ping, mumble), `--mute`, `--screenshot`.
- Textos en ES/EN completos en el `Locale` (con excepciones hardcodeadas, ver seccion 6).
- Sin economia ni progresion que penalice; practica offline sin costo.

**Brechas principales frente a GAG / XAG / WCAG**:

| Area | Referencia | Estado en BOBA | Propuesta |
|---|---|---|---|
| Navegacion con teclado | XAG 112, 107; WCAG 2.1.1; GAG | Menus solo mouse; campos de texto y keybinds si usan teclado | Modelo de foco por pantalla + Enter/Esc/flechas/Tab (doc 10) |
| Foco visible | XAG 113; WCAG 2.4.7, 2.4.11 | No existe en botones | Foco `GOLD_TEXT` 2 px + fondo + indicador; modales atrapan foco |
| Tamano de objetivo | WCAG 2.5.8 (24x24); Fitts | La mayoria >= 28 px; chips de 26 px y botones de 28-30 px | Subir chips y botones chicos a >= 32 px |
| Texto: tamano y escalado | XAG 101; WCAG 1.4.4, 1.4.10 | 3 tamanos de fuente; UI scale global; HUD puede quedar en 9 px a 75% en 720p | Piso de 12 px efectivo en HUD; tamano de texto independiente; max 200% |
| Contraste | XAG 102; WCAG 1.4.3, 1.4.11 | Falla `112,106,98` (3.10-3.46:1) y `138,132,124` (4.47:1) | Subir ambos; opcion alto contraste |
| Color | XAG 102, 103; GAG | Equipos y gema de ulti dependen del color | Combinar con forma/icono/patron; modo daltonismo |
| Subtitulos / cues visuales | XAG 103, 104; GAG | Audio generativo sin subtitulos; pings sin texto persistente | Subtitulos breves de ping/reliquia/anuncios; opcion on/off |
| Errores | XAG 115; WCAG 3.3.1, 3.3.3, 3.3.4 | Una linea sin wrap, sin validacion inline, fallback silencioso de puerto | Errores inline con wrap y sugerencia; validacion; confirmar antes de reset |
| Tiempo | XAG 116; WCAG 2.2.2 | Juego en tiempo real; escaneo LAN sin indicator; no hay pausa online | Estados de carga con progreso; cancelar conexion; pausa solo local (ya existe) |
| Movimiento / flashes | XAG 117, 118; WCAG 2.3.1 | Hit flash 0.72; sin opcion de reducir | Opcion "reducir flashes"; evitar pulsos fuertes; sin flashes > 3/s |
| Entrada / remapeo | GAG; XAG 107 | Remapeo de teclado completo; sin mando; sin conflicto visible | Aviso de conflicto de teclas; foco de teclado; mando opcional |
| Dificultad / ayuda | XAG 108, 109 | Bots de practica; sin dificultad configurable | Mantener sandbox; explicar objetivo en primer arranque y pausa |
| Documentacion | XAG 121; GAG | Tooltips y guia de controles; sin pantalla de ayuda | "Guia rapida" accesible desde pausa y Home; ayuda en 3 lineas |
| Salud mental | XAG 123 | N/A (juego competitivo sin monetizacion); pings limitados | Evitar dark patterns; no notificaciones intrusivas; respetar `--mute` |

**Nota de alcance**: BOBA es un juego de PC con mouse y teclado y sin consola objetivo; no
hace falta resolver lector de pantalla completo ni narracion de voz para el MVP, pero el
teclado, el foco, el contraste, el tamano de texto y las opciones de color/flashes son
baratos y de alto impacto. XAG 107/112/113 son la referencia mas concreta para menus.

**Prioridad**: Alta en teclado/foco/contraste/errores; Media en subtitulos, reducir
flashes, alto contraste y daltonismo; Baja en mando y lector de pantalla.

---

## 4. Texto y tipografia accesible

**Que hacen los grandes**:
- **XAG 101 (Text display)**: en PC 1080p, texto de cuerpo >= 18 px (36 px en 4K); en
  consola >= 26 px (52 px en 4K); permitir escalar hasta 200%; interlineado ~1.5x; cubrir
  todos los glifos del idioma; ofrecer una fuente sans-serif como opcion; preferir sentence
  case sobre todo mayusculas (salvo etiquetas de 1-2 palabras); alinear a izquierda/derecha
  segun idioma en vez de centrar o justificar parrafos.
- **WCAG 2.2**: 1.4.4 (redimensionar texto al 200% sin perdida), 1.4.10 (reflow a 320 CSS
  px de ancho), 1.4.12 (espaciado de texto, AAA/AA contexto).
- **Joseph Humfrey (inkle), *Designing Text UX for Effortless Reading* (GDC 2018)**: el
  texto en juegos tiene que ser facil de leer e interactuar; tecnicas de composicion,
  ritmo y control. *Practical Typography* (Butterick): cuerpo 15-25 px en pantalla,
  interlineado 120-145%, linea de 45-90 caracteres, usar negrita/cursiva con moderacion,
  evitar bloques en mayusculas y lineas muy largas. *Refactoring UI*: no confiar en el
  tamano para jerarquia si se puede usar color/peso; evitar grises de bajo contraste.

**Evidencia en BOBA (`ffi.rs:702-725`)**:
- Se cargan tres tamanos por peso: `bold_xs`/`medium_xs` 20 px, `bold_sm`/`medium_sm`
  36 px, `bold_lg`/`medium_lg` 64 px, con mipmaps y filtro trilineal. El HUD y menus
  escalan con `ui_scale` (efectivo 0.75-2.6x); `draw_medium`/`draw_bold` reciben tamanos
  arbitrarios en px (9-64). Claridad de render: buena.
- **Cobertura de glifos**: `32..=126` (ASCII), `160..=383` (Latin-1 + Latin Extended-A)
  menos `0x0149` y `0x017F`, mas `0x2013` (en dash), `0x2014` (em dash), `0x2022`
  (bullet). Cubre EN/ES/PT-BR/FR/DE/PL razonablemente (acentos, enie, signos de
  apertura, vocales con diacriticos). **No cubre**: `0x2026` (…), comillas tipograficas
  `0x2018/2019/201C/201D`, flechas, Latin Extended-B (por ejemplo `0x218/0x21B` rumano),
  griego, cirilico, CJK. Si un traductor usa `…` o comillas curvas, aparece un glifo
  faltante (tofu).
- **Problemas de tamano efectivo**: a UI scale 75% en 720p, `eff_s=0.75`: titulo del HUD
  12 px -> 9 px, stats 13.5 -> 10.1 px, teclas 15.5 -> 11.6 px; el modal de ajustes a
  `s=0.72` deja notas de 13 px en 9.4 px. El tooltip de pergamino tiene cuerpo de 14 px
  (por debajo de los 18 px de XAG 101 para PC 1080p, aunque el HUD de un juego suele tener
  excepciones para texto sobre el mundo; el tooltip si es texto de lectura).
- **Alineacion y mayusculas**: muchos botones y titulos usan mayusculas (aceptable en
  etiquetas cortas); los textos de error y tooltips son mixed case, bien. Los mensajes de
  error se dibujan centrados en una linea (screens.rs:792, 978, 1104) y pueden superar el
  ancho del panel; no hay reflow.
- **Escalado**: subir UI scale aumenta todo junto (botones y texto); a 160% en 720p, los
  menus pueden no caber (por eso los `min` con `sh`); no hay un control independiente de
  "tamano de letra" del HUD.

**Aplicacion a BOBA**:
- **Piso tipografico**: definir minimos por rol: cuerpo de tooltip/ayuda >= 15 px (ideal
  16-18 en 1080p); labels de HUD >= 12 px efectivos; errores >= 14 px; nunca menos de
  12 px efectivos en texto informativo. Implementar `max(min_px, size * eff_s)` en los
  puntos criticos (HUD, notas de ajustes, tooltip).
- **Tamano de texto independiente**: agregar `hud_text_scale_pct` (por ejemplo 80-140%)
  que ajuste solo fuentes del HUD/tooltips, no el layout de menus; o al menos un preset
  "Texto grande" que suba tooltip, recap, errores y anuncios. Esto cumple parte de XAG 101
  y WCAG 1.4.4 sin romper el HUD.
- **Ampliar glifos**: agregar `0x2026`, `0x2018`, `0x2019`, `0x201C`, `0x201D`, `0x00AB`,
  `0x00BB` (estos dos ya estan en 160..383), `0x2190-2193` si se usan flechas, y evaluar
  `0x218/0x21B` si se suma rumano. Agregar test de "todos los caracteres usados en
  `i18n/*.rs` estan en el rango de glifos cargados" (test unitario en `ffi.rs` o
  `i18n/mod.rs`) para que un traductor no introduzca tofu sin darse cuenta.
- **Interlineado y longitud**: en tooltips de 312 px, limite de ~38-45 caracteres por
  linea y leading >= 1.35x; en recap, lineas de hasta 70-90 caracteres con wrap real
  (`wrap_text` ya existe en ui.rs; reutilizarlo en errores).
- **Alineacion**: parrafos de ayuda a la izquierda; titulos y botones pueden seguir
  centrados. Evitar justificar (no se usa).
- **Fuente alternativa**: Alegreya Sans (bold/medium) es la unica familia; XAG 101 pide
  una sans-serif como opcion, lo cual ya es (Alegreya Sans es sans). No hace falta cambiar
  la fuente, si ofrecer contraste/tamano.

**Prioridad**: Alta (piso de tamano, glifos faltantes y test de cobertura: bajo);
Media (tamano de texto independiente: medio).

---

## 5. Contraste, color y cues adicionales

**Que hacen los grandes**: WCAG 2.2 AA (1.4.3) fija 4.5:1 para texto normal, 3:1 para
texto grande (>= 24 px o >= 18.66 px en negrita) y 3:1 para componentes/graficos
(1.4.11). XAG 102 agrega: no depender solo del color, ofrecer modo de alto contraste,
combinar color con forma/texto y disenar para baja vision; XAG 103 (Additional cues) pide
pistas redundantes para eventos criticos; XAG 104 cubre subtitulos y captions (incluye
sonidos importantes y direccion); GAG (Vision/Hearing) repite contraste, no solo color,
tamano, subtitulos y volumen separado.

**Medicion de BOBA** (detalle en doc 09): la mayoria de los textos cumple, pero:
- `112,106,98` sobre `STONE_BG` = 3.10:1 y sobre `STONE_INNER` = 3.46:1: **falla** para
  texto normal. Se usa en el slot vacio del lobby (screens.rs:2042) y es el gris "faint".
- `138,132,124` sobre `STONE_BG` = 4.47:1: **falla por poco** (nombre corto de hechizo no
  listo, ui.rs:662; y otros usos de texto secundario).
- `BRONZE` `154,126,78` = 4.31:1 sobre `STONE_BG`: **no** usarlo para texto chico; como
  borde/componente > 3:1 esta bien.
- Equipos: `52,128,218` (azul) = 4.14:1 y `208,56,52` (rojo) = 3.39:1 sobre `STONE_BG`;
  se usan como relleno de cabecera y barras, no como texto (los titulos son `WHITE`), asi
  que cumplen 3:1 como graficos; pero el significado "azul vs rojo" y "ulti lista" no
  tiene una segunda pista.
- Botones con fondo `58,52,46` + texto `242,236,222`: contraste texto/fondo alto; el borde
  `BRONZE` 4.31 y el borde hover `BRONZE_HI` alto; los estados deshabilitados no existen
  hoy.
- `PARCHMENT_BG` + `INK_DARK` 10.58:1 y `INK_MUTED` 5.96:1: bien.
- Error `255,112,98` 6.11:1: bien.
- Estado `hud_spell` no listo (`138,132,124`) 4.47: falla por 0.03; el de mana insuficiente
  se pinta en azul `68,126,212` (borde) y el coste en rojo; verificar contraste del coste
  rojo si se dibuja sobre fondo oscuro.

**Aplicacion a BOBA**:
- **Corregir paleta**: `faint` a `154,146,128` (5.36:1 sobre `STONE_BG`); `muted` a
  `170,162,148` (~7:1); reservar `112,106,98` solo para texto decorativo no informativo.
- **Alto contraste**: opcion en Ajustes que cambie fondos de panel a casi negro opaco y
  textos secundarios a >= 12:1; util para pantallas con glare (XAG 102).
- **Forma ademas de color**: equipo (muesca/icono/posicion), gema de ulti (llena/vacia +
  numero), estados (chip con icono), pips de calor (ya tienen cantidad).
- **Modo daltonismo**: paleta alternativa azul/naranja o azul/amarillo para equipos y
  estados; no es caro (constantes de color) y se prueba con simulador.
- **Cues adicionales / subtitulos**: para pings, reliquia lista, torreta reforzada,
  inicio de partida, cuenta regresiva de respawn y anuncios, mostrar texto breve en banda
  de anuncios/chat (localizado) cuando el jugador active "Subtitulos" (default ON si
  `--mute` no; opcion visible). XAG 104 aplica a sonidos importantes; BOBA ya tiene
  version visual de muchos (VFX), pero pings y audio de torreta/mumble necesitan texto.
- **No comunicar solo por color los errores de formulario**: icono + texto rojo +
  borde del campo, no solo borde rojo.

**Prioridad**: Alta (corregir dos grises: cambio de 2 lineas); Media (alto contraste,
daltonismo, subtitulos).

---

## 6. Movimiento, tiempo, fotosensibilidad y salud

**Que hacen los grandes**: XAG 116 (Time limits) pide que si hay timeouts, el jugador
pueda extenderlos/desactivarlos o al menos que sean generosos; XAG 117 (Motion &
distractions) pide evitar movimiento/parpadeo no esencial y ofrecer controles de camara/
efectos; XAG 118 (Photosensitivity) pide evitar flashes > 3 por segundo y ofrecer
desactivar efectos; WCAG 2.2.2 (A) exige pausar/detener/ocultar contenido en movimiento o
auto-actualizado que dure > 5 s y se inicie solo; WCAG 2.3.1 (A) proibe flashes > 3/s.
XAG 123 (Mental health best practices) recomienda evitar mecanicas abusivas (FOMO,
presion, monetizacion agresiva) y respetar el tiempo del jugador.

**Evidencia en BOBA**:
- **Sin screen shake** en el cliente (no se encontro `shake` en `*.rs`); si hay
  `uHitFlash` (shader.rs:135/197-199) que mezcla el color del modelo con blanco hasta
  0.72 durante un golpe (rig.rs:155/224/563), y flashes de impacto en VFX. No hay opcion
  de reducirlos ni de desactivar animaciones de fondo (`animated_env` existe y se puede
  apagar, bien).
- **Tiempo**: el juego en si es en tiempo real (no se puede "pausar" una partida online);
  el sandbox/local tiene pausa (Esc) que detiene la simulacion. El escaneo LAN, la cola
  de conexion y los countdowns de lobby (`Starting in {:.1}s`) son timeouts no ajustables;
  el countdown de lobby deberia ser solo informativo (el jugador ya acepto ready).
- **Pausa**: `paused` solo local; en online no se pausa, correcto para un MOBA.
- **VFX**: hay VFX de habilidades, popups de dano, ambiente animado, portal, etc. Sin
  datos de flashes por segundo; el riesgo de fotosensibilidad parece bajo, pero conviene
  una opcion de "reducir flashes/efectos" y revisar que ningun VFX parpadee > 3 veces por
  segundo (por ejemplo, escudos, reliquias, pulses de habilidad).
- **Monetizacion / FOMO**: no existe; sin pases, tienda ni energia. Bien.
- **Cierre de ventana**: `SetExitKey(KEY_NULL)` obliga a usar el boton Salir, que cierra
  de inmediato; un jugador puede cerrar sin querer con un click. Confirmacion (doc 10).

**Aplicacion a BOBA**:
- **Opcion "Reducir flashes y efectos"**: baja `uHitFlash` (por ejemplo 0.72 -> 0.25),
  reduce o apaga pulsos/parpadeos de VFX de UI (gema de ulti, anuncios, hover), y limita
  la animacion de fondo si `animated_env` esta prendido. Persistir en settings.
- **Sin flashes > 3/s**: auditar VFX con transiciones de color/alfa repetidas; cualquier
  pulso de "alerta" debe ser un fade suave (1 Hz o menos), nunca estrobo.
- **Carga y timeouts**: escaneo LAN con spinner y "Cancelar" no aplica (es cancelable al
  salir); conexion con timeout visible y "Cancelar/Reintentar"; countdown de lobby
  informativo (no bloquea acciones).
- **Pausa local**: ya existe; en pausa, el fondo sigue animado? si `animated_env` corre
  con la pausa, evaluar congelarlo; ademas, en pausa records de teclas.
- **Salud**: no agregar notificaciones fuera del juego, ni "rachas"/presion por jugar
  todos los dias; el diseño actual de sesiones cortas ARAM ya es saludable.

**Prioridad**: Media (opcion reducir flashes y auditoria de VFX: esfuerzo bajo/medio).

---

## 7. Localizacion (i18n) y calidad de texto

**Que hacen los grandes**: tratan la localizacion como parte del diseño, no como una capa
posterior: todos los strings viven en un unico recurso por idioma, se escriben con
longitud variable en mente (el aleman/frances/espanol suelen ser 20-35% mas largos que el
ingles), se prueban con pseudo-localizacion, no se concatenan fragmentos, y las fuentes
cubren los glifos de cada idioma. Krug y las guias de texto accesible suman: frases cortas,
lenguaje llano y voz activa. El GDC de inkle sobre Text UX aplica igual a dialogos, tips y
tooltips.

**Arquitectura actual de BOBA**:
- `i18n/mod.rs`: `enum Language { En (default), Es }`, `ALL = [En, Es]`, `code()`,
  `short_tag()`, `native_name()`, `from_code()`, `next()`, `locale()` devuelve
  `&'static Locale`.
- `i18n/en.rs` y `es.rs`: struct `Locale` con todos los campos; el compilador garantiza
  que ambos tengan las mismas claves. Buen patron.
- Selector de idioma: en Home arriba a la derecha; con `ALL.len() <= 2` cicla directo
  (`Language::next()`), con mas de 2 abre dropdown (`lang_dropdown_open`); en Ajustes >
  Gameplay hay otro boton que cicla. Los cambios se guardan al instante (`settings.save()`).
- `Language::from_code` cae a `En` para cualquier codigo desconocido; el default es `En`
  (no detecta SO).
- **Textos de campeones**: `loc.champion(c)` devuelve nombres/titulos/pasivas/hechizos
  localizados; el lobby y el HUD usan `cloc.title`, `cloc.passive_name`, `cloc.spells[i].name`.
- **Setup del nombre de jugador**: por defecto `loc.default_player_name`; si el jugador
  no lo edito, sigue al idioma (se guarda vacio en settings, screens.rs:1136-1145). Buen
  detalle.
- **Persistencia de idioma**: `lang=` en `boba_settings.cfg`; `load()` lo aplica.

**Auditoria de strings hardcodeados** (visibles al usuario, al 2026-12-29):

| Texto | Ubicacion | Problema | Propuesta |
|---|---|---|---|
| `"NEXT"` | screens.rs:1038 | Boton de rotar nombre de sala en HostSetup; solo EN | `loc.host_next_name` (ES: "Otro nombre") |
| `"Toggle"` / `"Hold"` | screens.rs:1578 | Modo de Target Champions Only en Gameplay; solo EN | `loc.set_tco_mode_toggle` / `_hold` |
| `"BOBA 3v3 ARAM"` | screens.rs:1866 | Fallback del nombre de sala en header de lobby | `loc.lobby_default_title` o derivar del locale |
| `"Lumbridge Bridge"` | screens.rs:174 | Fallback si `default_server_names` esta vacio; referencia a otro juego y solo EN | Usar `loc.default_server_names[0]` y un fallback localizado |
| `"SMART"`, `"IND"`, `"CLICK"` | settings.rs:68-70 | Tags de modo de casteo en botones de Controls (`Q: SMART`) | Etiquetas cortas localizadas (ES: "LISTO"/"IND"/"CLIC") o nombres completos |
| `"[FORT]"` | ui.rs:216 | Etiqueta de torreta reforzada sobre la barra | `loc.hud_fortified_tag` (ES: "REFORZADA") y tooltip |
| `"K/D: ..."` | ui.rs:386, 389 | HUD superior; `K/D` y formato fijos | `loc.hud_kd_format` o `hud_kills`/`hud_deaths` |
| `"ON"` / `"OFF"` | ui.rs:393 | Toggle de IA de sparring en local | `loc.set_on` / `loc.set_off` |
| `"AD ... AP ..."` | ui.rs:507, 1121 | Stats del panel y target frame (abreviaturas universales, pero el formato/espacios puede variar) | Aceptable como abreviaturas, pero pasarlo por locale o documentar como no traducible |
| `"DEATH RECAP [+]"`, `"DEATH RECAP (...)"`, `"AD ... AP ... total"`, `"CC"` | ui.rs:1157, 1194, 1221 | Drawer y cabecera del recap; solo EN | `loc.recap_drawer_title`, `recap_drawer_header`, `recap_total_fmt`, `recap_cc_short` |
| `"FPS"`, `"ms"`, `"UDP"`, `"Ping"` | ui.rs:382-383, screens.rs:1869-1872, browser | Unidades/etiquetas tecnicas; en ES "Ping" y "ms" se entienden, "UDP" es tecnico | `loc.lobby_ping_format`, `loc.lobby_udp_tag`, o aceptar como unidades universales documentadas |
| `"(+AI)"` | screens.rs (fila de servidor) | Solo EN | `loc.browser_ai_suffix` (ES: "(+IA)") |
| `"(Host)"`, `"(You)"` | - | Ya localizados (`lobby_host_tag`, `lobby_you_tag`) | OK |
| Nombres de teclas (`"Q"`, `"W"`, ...) | HUD/settings | Simbolos de teclado, no traducibles | OK |
| `"Set unbound"`, `"Press a key..."` | - | Ya localizados (`set_unbound`, `set_press_key`) | OK |

**Riesgos de localizacion**:
- **Longitud**: los textos en ES suelen ser 15-30% mas largos que EN. Las lineas de error
  sin wrap (screens.rs:792/978/1104), el header del lobby (una linea con nombre + UDP +
  Ping, 19 px), las tarjetas de campeon (nombre con `nsz.min(card_w * 0.22)`), los botones
  de host en lobby (`btn_fs = (15*s).min(btn_w * 0.085)`, pueden quedar muy chicos) y las
  etiquetas del HUD tienen riesgo de recorte o desborde.
- **Genero y concordancia**: ES usa "Listo/Lista", "Elegí/Elige"; el struct `Locale` no
  tiene macros de pluralizacion; evitar concatenar ("1 jugador" vs "2 jugadores") o usar
  formatos que funcionen en ambos ("{n} jugadores" con n>=1; el lobby tiene 3 slots fijos,
  revisar textos de conteo como "1/3").
- **Formato de numeros/fechas**: `format!("{:.1}s", ...)` usa punto decimal; en ES es
  comun la coma, pero en juegos de PC se acepta punto; si se quiere pulir, usar helper de
  locale. Duracion del recap y cooldowns usan decimales.
- **Mayusculas**: etiquetas de botones se dibujan tal cual vienen del locale; en ES
  "Sandbox de práctica (offline)" ya esta en mayusculas en el locale; no aplicar
  `.to_uppercase()` en runtime (puede romper acentos en algunas fuentes o alargar strings).
- **Glifos**: si se usan `…`, comillas tipograficas o flechas en traducciones, hoy faltan
  en la carga de `ffi.rs` (ver seccion 4).
- **Selector de idioma**: con 2 idiomas cicla y guarda al instante; en Home el boton mide
  136 px de ancho y el nombre nativo ("Español") + `[ES]` entra justo; para nombres mas
  largos (por ejemplo "Português (Brasil)") el dropdown deberia usarse siempre o medir el
  ancho. El dropdown existe para `ALL.len() > 2`; probar con 3+ idiomas.
- **Deteccion de SO**: al no haber `boba_settings.cfg`, detectar locale del sistema para
  el primer arranque (ES si el SO esta en espanol) mejora la primera impresion y no rompe
  nada; guardar la eleccion del jugador despues.

**Aplicacion a BOBA**:
- Mover todos los strings de la tabla a `Locale` (en/es) con el mismo nombre de campo en
  ambos; usar el compilador como red.
- Agregar **test de cobertura de glifos** (recorrer todos los `&str` de `Locale`? el struct
  no es iterable hoy; al menos un test que escanee `i18n/en.rs` y `i18n/es.rs` con
  `include_str!` y verifique que cada `char` no-ASCII este en el rango cargado) y un test
  de que `en.rs` y `es.rs` no tienen strings vacios.
- **Pseudo-localizacion**: script o feature de debug que transforme cada string con prefijo
  `[~~ ]` y acentos/extension +30% para probar cortes en capturas; correr con `--screenshot`
  en 1280x720, 1920x1080 y con UI 75/100/160.
- **Wrap en todo texto variable**: errores, header de lobby (partir en 2 lineas: nombre en
  una, conexion/ping en otra), chips de servidor, botones de host en lobby (permitir 2
  lineas o acortar etiquetas en ES).
- **Nombres de campeon en tarjetas**: el tamano ya se adapta al ancho; si el nombre en ES
  es mas largo, permitir reduccion hasta 13 px o truncar con tooltip.
- **Documentar unidades universales**: `ms`, `FPS`, `UDP`, `AD/AP/MR` pueden quedar como
  unidades tecnicas no traducidas siempre que el label que las acompana si lo este
  ("Ping", "Cuadros por segundo" en tooltip, "Daño fisico/magico" en tooltip).
- **Idioma por defecto**: detectar SO en primer arranque; agregar `Language::ALL` mas
  idiomas solo cuando la fuente cubra sus glifos (test de glifos lo fuerza).

**Prioridad**: Alta (strings de la tabla + test de glifos + wrap de errores; esfuerzo
bajo/medio); Media (pseudo-localizacion y deteccion de SO).

---

## 8. Plan de pruebas de accesibilidad y onboarding

**Que hacen los grandes**: prueban con personas reales tareas concretas y con ajustes
extremes (solo teclado, sin audio, 200% de zoom, contraste bajo, mando si aplica). Gould y
Lewis (1985) ya decian: conocer a los usuarios, testear temprano y medir. En juegos, Hodent
e Isbister/Hodent recomiendan preguntas cortas y observacion, no solo encuestas.

**Protocolo minimo para BOBA** (1 hora, 3-5 personas):
1. **Primer contacto (sin ayuda)**: abrir BOBA, jugar un sandbox 2 minutos, entrar y salir
   de una partida LAN. Observar donde dudan; no explicar nada.
2. **Teclado solo**: desconectar el mouse (o no usarlo) e intentar: cambiar idioma, entrar
   a Host, escribir nombre/puerto, crear lobby, cambiar campeon, salir de la partida,
   volver al menu. Criterio actual: falla casi todo; objetivo tras el plan: todo.
3. **UI al 75% y 160%** en 1280x720 y 1920x1080: leer vida, mana, cooldown, nombre de
   campeon, texto de error, tooltip. Criterio: ningun texto informativo < 12 px efectivos.
4. **Escala de grises / simulador de daltonismo**: capturar partida y lobby; distinguir
   equipo azul/rojo, vida/escudo, ulti lista, estados, reliquia. Criterio: todas las
   distinciones sobreviven sin color.
5. **Sin audio (`--mute`)**: jugar 2 minutos; confirmar que pings, anuncios de reliquia y
   estados se entienden por texto/visual.
6. **Pseudo-localizacion ES +30%**: capturas de Home, Browser, Host, Lobby, Ajustes,
   Pausa, Outcome, Errores; buscar cortes y desbordes.
7. **Red lenta/caida**: cortar el host a mitad de partida; revisar mensaje y salida.
8. **Preguntas de Hodent**: "que es esto?", "como se usa?", "por que importa?" sobre Home,
   Lobby y HUD.

**Automatizable con el repo**:
- test de glifos de i18n;
- tests de parseo de `GameSettings` para claves nuevas y valores fuera de rango;
- `cargo test --workspace` (sin warnings) para no romper presupuesto;
- `--screenshot` para comparar capturas antes/despues en cada cambio de layout (guardar en
  carpeta temporal, no en el repo);
- script externo que calcule contraste de los colores de la paleta (como el usado para
  este doc) al cambiar `Color::rgb` en `screens.rs`/`ui.rs`.

**Prioridad**: Media (protocolo manual; los tests de i18n son baratos y van con la
implementacion).

---

## 9. Checklist de onboarding, accesibilidad y localizacion

- [ ] Un jugador nuevo entiende objetivo y controles basicos en < 30 s sin leer un
      manual, con maximo 3 items por pantalla de aprendizaje.
- [ ] Existe una ruta recomendada para practicar (sandbox) y no castiga el error.
- [ ] Todos los botones son alcanzables con teclado y tienen foco visible (XAG 113).
- [ ] Los toggles muestran su estado con forma/texto, no solo color.
- [ ] Ningun texto informativo tiene contraste < 4.5:1; `faint` y `muted` corregidos.
- [ ] La info critica no depende solo del color (equipo, ulti, estados, reliquia).
- [ ] El texto de cuerpo del HUD/tooltips no baja de 12/15 px efectivos; se puede agrandar
      sin romper el layout.
- [ ] Existe opcion de reducir flashes/efectos y de subtitulos para cues de audio.
- [ ] Los errores y estados de carga tienen wrap, progreso y accion (reintentar/cancelar).
- [ ] Todos los strings visibles salen de `Locale`; no hay `NEXT`, `Toggle`, `Hold`,
      `[FORT]`, `K/D`, `ON/OFF`, `SMART/IND/CLICK`, `DEATH RECAP` sueltos.
- [ ] Los glifos usados por EN/ES (y futuros idiomas) estan cargados; hay test que lo
      verifica.
- [ ] El texto en ES entra en botones, cabeceras, tarjetas y errores a 75/100/160% y en
      1280x720 / 1920x1080.
- [ ] `--mute`, `--screenshot` y partida sin audio siguen siendo jugables y comprensibles.

---

## Fuentes

- Celia Hodent, *The Gamer's Brain: How Neuroscience and UX Can Impact Video Game Design*
  (Routledge, 2017): <https://www.routledge.com/The-Gamers-Brain-How-Neuroscience-and-UX-Can-Impact-Video-Game-Design/Hodent/p/book/9781138792951>
- Celia Hodent, *The Psychology of Video Games* (Routledge, 2020):
  <https://www.routledge.com/The-Psychology-of-Video-Games/Hodent/p/book/9780367366490>
- Celia Hodent, *The Gamer's Brain, Part 2: UX of Onboarding and Player Engagement*
  (GDC 2016): <https://youtu.be/Paf6B1jleCo>; notas: <https://celiahodent.com/gamers-brain-ux-onboarding/>
- Celia Hodent, *The Gamer's Brain, Part 3: UX, Engagement, Immersion, Retention*:
  <https://celiahodent.com/gamers-brain-part-3-ux-engagement-immersion-retention-gdc17-talk/>
- Katherine Isbister y Celia Hodent (eds.), *Game Usability* (2a ed., Routledge, 2022):
  <https://www.routledge.com/Game-Usability-Advice-from-the-Experts-for-Advancing-UX-Strategy-and-Practice-in-Videogames/Isbister-Hodent/p/book/9780367685638>
- Elisabetta Silli, *Designing the Tutorial for The Last of Us* (GDC 2014):
  <https://youtu.be/7L71MA4Bq2s>
- Extra Credits, *Tutorials 101 - How to Design a Good Game Tutorial* (2012):
  <https://youtu.be/BCPcn-Q5nKE>
- Joseph Humfrey (inkle), *Designing Text UX for Effortless Reading* (GDC 2018):
  <https://youtu.be/x4G8UNiE560>
- Raph Koster, *A Theory of Fun for Game Design* (2a ed., O'Reilly, 2013):
  <https://raphkoster.com/games/a-theory-of-fun/>
- Game Accessibility Guidelines, lista completa: <https://gameaccessibilityguidelines.com/full-list/>
- Xbox Accessibility Guidelines (overview): <https://learn.microsoft.com/en-us/gaming/accessibility/guidelines>
- XAG 101 Text display:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-101-text-display>
- XAG 102 Contrast:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-102-contrast>
- XAG 103 Additional cues:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-103-additional-cues>
- XAG 104 Subtitles & captions:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-104-subtitles-captions>
- XAG 107 Input:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-107-input>
- XAG 109 Objective clarity:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-109-objective-clarity>
- XAG 112 UI navigation:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-112-ui-navigation>
- XAG 113 UI focus handling:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-113-ui-focus-handling>
- XAG 114 UI context:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-114-ui-context>
- XAG 115 Error messages:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-115-error-messages>
- XAG 116 Time limits:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-116-time-limits>
- XAG 117 Motion & distractions:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-117-visual-distractions-motion>
- XAG 118 Photosensitivity:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-118-photosensitivity>
- XAG 123 Mental health best practices:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-123-mental-health-best-practices>
- W3C, *WCAG 2.2 Quick Reference* (1.4.3, 1.4.4, 1.4.10, 1.4.11, 2.1.1, 2.2.2, 2.3.1,
  2.4.7, 2.4.11, 2.5.8, 3.3.1, 3.3.3, 3.3.4): <https://www.w3.org/WAI/WCAG22/quickref/>
- Matthew Butterick, *Practical Typography*: <https://practicaltypography.com/>
- Adam Wathan y Steve Schoger, *Refactoring UI*: <https://www.refactoringui.com/>
- Referencias cruzadas: [`06-bots-practica-y-onboarding.md`](06-bots-practica-y-onboarding.md),
  [`08-principios-ui-ux-para-juegos.md`](08-principios-ui-ux-para-juegos.md),
  [`09-hud-legibilidad-en-combate.md`](09-hud-legibilidad-en-combate.md),
  [`10-menus-navegacion-y-flujos.md`](10-menus-navegacion-y-flujos.md),
  [`12-auditoria-ui-boba.md`](12-auditoria-ui-boba.md).
- Codigo BOBA citado (al 2026-12-29): `crates/boba-client/src/ffi.rs`, `i18n/mod.rs`,
  `i18n/en.rs`, `i18n/es.rs`, `screens.rs`, `ui.rs`, `settings.rs`, `main.rs`, `shader.rs`,
  `rig.rs`.
