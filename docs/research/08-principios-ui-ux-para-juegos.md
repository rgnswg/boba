# 08 - Principios de UI/UX para juegos

La interfaz de BOBA es *immediate mode*: se dibuja y se resuelve todo en el mismo frame, con
una paleta propia (piedra, bronce, pergamino, oro), dos idiomas y una navegacion pensada
inicialmente para mouse. Antes de tocar un solo pixel conviene separar dos cosas:

1. **Principios generales de interfaz** (los mismos que aplican a software, pero con
   consecuencias mas duras en un juego: el jugador esta distraido, apurado y con las manos
   ocupadas).
2. **Patrones especificos de juegos** (HUD, menus que pertenecen al mundo, onboarding,
   accesibilidad de mando/teclado).

Este documento junta la teoria base y la traduce a decisiones concretas de BOBA. Los
documentos 09 (HUD), 10 (menus y flujos), 11 (onboarding, accesibilidad y localizacion) y 12
(auditoria del codigo actual) aplican estos principios en detalle.

---

## 1. Las 10 heuristicas de Nielsen aplicadas a videojuegos

**Que hacen los grandes**: usan las heuristicas clasicas de usabilidad como lista de
verificacion de diseño, incluso en juegos donde la "tarea" es divertirse. Alita Kendrick
(NN/g, 2019-05-19) muestra cada heuristica con un ejemplo real de videojuego y senala que
el principio no cambia, pero el costo de fallar es mas alto porque el jugador no tiene
tiempo de leer un manual.

| Heuristica | Ejemplo de Kendrick | Traduccion a BOBA |
|---|---|---|
| 1. Visibilidad del estado | Medidores de vida de Zelda: BOTW | La barra de vida, mana, cooldowns y estados del HUD tienen que cambiar en el mismo frame en que cambia el estado. Ojo: los estados `hud_attack_move`, `hud_tco_active`, `hud_in_bush` (ui.rs:515-519) son solo texto de color a 12 px; agregar icono o etiqueta clara. |
| 2. Sistema y mundo real | PUBG usa nombres reales de armas; Apex inventa "G7 Scout" y sube la carga | Usar palabras que el jugador de BOBA ya conoce ("FRENAR", "ATACAR", "LISTO") en vez de jerga interna (`TCO`, `FORT`, `SMART/IND/CLICK`). |
| 3. Control y libertad | Undo visible en el Chess de iOS | Siempre tiene que haber una salida: Esc/Back visible en cada submenu, cancelar en confirmaciones y "volver" en selector y outcome. Hoy `ServerBrowser` y `HostSetup` no tienen Esc de vuelta (main.rs:678 solo cierra settings). |
| 4. Consistencia y estandares | Xbox: A = saltar; Mirror's Edge lo puso en LB y confundio a todos | Un solo `draw_button` (screens.rs:577), un solo estilo de foco, un solo comportamiento de Esc/Enter, botones primarios/secundarios con jerarquia estable. Etiquetas como `"NEXT"` o `"Toggle"`/`"Hold"` hardcodeadas rompen consistencia entre idiomas. |
| 5. Prevencion de errores | Smash Bros confirma antes de salir de una partida | Confirmar solo lo irreversible: salir de partida online (ya existe `draw_leave_confirm`), resetear ajustes, abandonar lobby host; no confirmar lo reversible. Validar el puerto en linea, no caer en `unwrap_or(DEFAULT_PORT)` (screens.rs:1124). |
| 6. Reconocimiento antes que recuerdo | RDR2 muestra los controles contextuales del caballo solo cuando importan | Mostrar teclas en cada slot del HUD (ya se hace), recordar el binding en tooltips y ajustes, y evitar que el jugador tenga que memorizar que hace `RESET DEFAULTS` (solo aparece en la pestana Controls, screens.rs:1808-1814). |
| 7. Flexibilidad y eficiencia | Atajos y binds de CS:GO para expertos | Mantener atajos para expertos (F2 bots, F3 debug, Tab scoreboard, F11 borderless) y sumar aceleradores de teclado en menus (Enter, Esc, flechas, Tab) sin ensuciar la primera experiencia. |
| 8. Diseño estetico y minimalista | Mario Kart 8 Deluxe deja la pantalla limpia y la informacion en las esquinas | Divulgacion progresiva: ajustes avanzados detras de pestanas, opciones de host detras de "Host", guia de teclas en tooltip. Nada que compita con la pelea en el centro de la pantalla. |
| 9. Ayudar a reconocer y recuperarse de errores | Subway Surfers explica en lenguaje llano que faltan llaves | Errores de conexion y de validacion en lenguaje claro, junto al campo o accion que fallo, con sugerencia ("proba otro puerto", "revisa la IP", "reintentar"). Hoy son una linea centrada de 13.5-14.5 px sin wrap (screens.rs:792, 978, 1104). |
| 10. Ayuda y documentacion | PUBG Mobile tiene Help visible, agrupado y buscable | BOBA no tiene una pantalla de ayuda: los tooltips, la guia de teclas en Ajustes > Controles y una futura "Guia rapida" en sandbox cubren ese rol. Mantenerla corta y orientada a tareas ("que es / como se usa / por que importa"). |

**Aplicacion a BOBA**: usar la tabla como checklist en cada PR de UI. Las heuristicas 1, 3, 4,
5 y 9 son las que hoy tienen brechas mas concretas (ver doc 12).

**Prioridad**: Alta (marco de trabajo, costo cero).

---

## 2. Tiempos de respuesta: 0.1 s, 1 s y 10 s

**Que hacen los grandes**: calibran el feedback de la interfaz contra los limites de
percepcion humanos. Jakob Nielsen ("Response Times: The 3 Important Limits", 1993) los
resume asi:

- **0.1 s**: la respuesta se siente instantanea. Si el boton no cambia visualmente en ese
  rango, el jugador cree que el clic no se registro.
- **1 s**: el limite para no interrumpir el flujo mental. Hasta 1 s se tolera sin indicador
  de progreso, pero el feedback tiene que ser inmediato.
- **10 s**: el limite para mantener la atencion en la tarea. Pasado ese tiempo hace falta un
  indicador de progreso con porcentaje o tiempo estimado y una forma de cancelar.

La Ley de Doherty (Laws of UX) agrega un umbral practico: la interaccion se siente
"instantanea" por debajo de **400 ms**; por encima, la atencion se rompe y conviene cubrir
con feedback (transicion, hover, estado "procesando").

**Evidencia en BOBA**:
- El HUD y los menus son *immediate mode*: hover, click y cambios de estado se ven en el
  siguiente frame, asi que el limite de 0.1 s se cumple por construccion en lo visual.
- `draw_button` (screens.rs:577) solo tiene estado *hover*: cambia fondo, borde y texto,
  pero no hay estado *pressed* ni *focus*. Un clic se resuelve en el mismo frame, pero el
  unico feedback de "recibido" es la accion siguiente.
- `draw_pct_slider` (screens.rs:514) muestra el valor pendiente mientras se arrastra
  (`pct_slider_value`), lo cual es buen feedback; pero solo se confirma al soltar.
- La exploracion LAN (`browser_scanning`, screens.rs:818) es una etiqueta estatica: no hay
  spinner, tiempo transcurrido ni ultimo escaneo. Si el jugador escucha un silencio de red,
  no sabe si BOBA esta buscando o se colgo.
- Las operaciones de guardado (`settings.save()` en settings.rs:557) escriben un archivo
  chico de forma sincronica; el costo es minimo, pero no hay confirmacion visual de "guardado"
  ni manejo de error si falla la escritura.
- Las transiciones entre `AppScreen` (menu, lobby, partida) son cortes secos. En partida el
  `MatchStart` suena al entrar; en menus casi no hay audio (ver doc 10).

**Aplicacion a BOBA**:
- **Regla de los 0.1 s**: todo boton debe responder al *mouse down* con un cambio visible
  (borde `BRONZE_HI`, fondo +12, texto `GOLD_TEXT`) y al *mouse up* con la accion. Nada de
  acciones disparadas solo en `IsMouseButtonPressed` sin feedback previo de hover.
- **Regla de los 400 ms**: cualquier accion que pueda tardar (escanear LAN, conectar a IP,
  guardar ajustes, empezar partida) muestra un estado intermedio inmediato en el mismo lugar
  del boton ("Buscando...", "Conectando...", "Guardado") y se puede cancelar con Esc.
- **Regla de los 10 s**: si la conexion supera los 10 s, mostrar progreso/contador y ofrecer
  "Cancelar" o "Reintentar". Revisar `net_client.rs` para exponer el tiempo de espera y no
  dejar al jugador en `lobby_connecting` (screens.rs:1867-1868) sin salida.
- En el HUD, los popups de daño/feedback deben aparecer en el mismo tick que el evento; los
  anuncios de objetivo (reliquia, inhibidor, oleada) deben tener una duracion legible
  (2-4 s) y no tapar el primer plano de lectura.

**Prioridad**: Alta (estados de carga y confirmacion visual; bajo esfuerzo).

---

## 3. Carga cognitiva y divulgacion progresiva

**Que hacen los grandes**: reducen la carga *extrana* (la que causa el diseño) y dejan la
carga *intrinseca* (la dificultad propia del juego). Kathryn Whitenton (NN/g, 2013-12-22)
distingue ambas y recomienda eliminar informacion irrelevante, agrupar, usar patrones
familiares y ayudar a la memoria de trabajo. Jakob Nielsen ("Progressive Disclosure",
2006-12-03) propone mostrar primero lo esencial y esconder lo avanzado o raro en pantallas
secundarias, con una progresion obvia; dos niveles suelen ser suficientes.

**Evidencia en BOBA**:
- **Bien**: los ajustes ya estan separados en 5 pestanas (Graphics/UI/Audio/Controls/Gameplay,
  screens.rs:1149). El HUD inferior concentra solo lo que se usa en pelea (retrato, nombre,
  stats, pasiva, Q/W/E/R, vida/mana, casteo). La pantalla de host separa nombre, puerto,
  bots y opciones de partida.
- **Mal**: el menu principal presenta cinco acciones con el mismo peso visual (Jugar,
  Hostear, Sandbox, Ajustes, Salir) y no hay una ruta recomendada ni explicacion de una
  linea de que hace cada modo. "JUGAR" y "HOSTEAR" compiten; un jugador nuevo no sabe cual
  elegir para jugar solo.
- El modal de ajustes tiene 5 pestanas y hasta 4-6 controles por pestana; esta bien, pero
  `RESET DEFAULTS` aparece solo en Controls y resetea tambien `cast_modes` (screens.rs:1810-1811),
  una accion que el jugador no asocia con "controles".
- El lobby muestra 3 columnas, 10 cartas de campeon, opciones de host, ping, estado y
  botones de ready/salir. En 1280x720 con UI scale bajo, la densidad puede volverse
  dificil de escanear (fuentes de 12-14 px).
- `draw_lobby_screen` dibuja los botones de host (`3v3 BOTS`, `CHAMP SWAP`, `TEAM SWAP`)
  iguales para todos, aunque solo el host puede usarlos (`host_clicked = clicked && settings_host`,
  screens.rs:1962). Eso es carga cognitiva inutil para el invitado.

**Aplicacion a BOBA**:
- Aplicar **jerarquia de acciones**: una accion primaria por pantalla (Jugar en Home,
  Create Lobby en Host, Ready en Lobby, Save & Close en Ajustes) y el resto secundarias
  con menos contraste/saturacion. En Home, separar "Jugar online" (Jugar / Hostear) de
  "Practicar" (Sandbox) y "Sistema" (Ajustes / Salir).
- **Divulgacion progresiva real**: el host no necesita las opciones de intercambio de
  campeon/equipo en la primera capa; pueden vivir detras de un boton "Reglas" o un toggle
  expandible. El jugador nuevo no necesita ver 10 cartas con estadisticas: mostrar nombre,
  rol y una linea de habilidad, con detalle en tooltip.
- **Una sola fuente de verdad por concepto**: "Reset" debe estar en cada pestana que tenga
  valores por defecto, o una sola vez en el pie con alcance claro ("Restablecer todos los
  ajustes") y confirmacion.
- En partida, la carga de lectura principal es la pelea. Cualquier panel nuevo (scoreboard,
  recap, tooltip, rueda de ping) debe abrirse bajo demanda y cerrarse con la misma tecla.
  `Tab` para scoreboard ya funciona asi (main.rs:2401).

**Prioridad**: Alta (jerarquia de Home y lobby; costo bajo/medio).

---

## 4. Reconocimiento antes que recuerdo y memoria de trabajo

**Que hacen los grandes**: disenan para que el jugador *reconozca* opciones y estado en
pantalla, en vez de tener que *recordarlos*. Raluca Budiu (NN/g, 2024-01-15) explica que el
reconocimiento es mas facil que el recuerdo porque la info esta a la vista; las interfaces
deben mostrar opciones, contexto y pistas en el momento en que se necesitan.

La memoria de trabajo es limitada: Miller popularizo "7 +/- 2" items (Laws of UX), pero
Celia Hodent trabaja con un rango mas realista de **5 +/- 2** en situacion de juego y
recomienda **3 items como maximo** cuando se esta ensenando algo nuevo (ver doc 11). La Ley
de Tesler dice que la complejidad no desaparece: se mueve del jugador al sistema.

**Evidencia en BOBA**:
- **Bien**: cada slot de habilidad muestra su tecla (`key_lbl`, ui.rs:635), el coste de mana
  se pinta rojo si no alcanza, el tooltip de pergamino muestra la descripcion completa con
  `Hold [Shift]` para numeros exactos (ui.rs:767, 875). El scoreboard esta a `Tab` y se
  recuerda en el HUD (`TAB: Scoreboard`, ui.rs:386-390).
- **Mal**: el bono de `Reinforced Armor`, el `Warming Up` de torreta y el estado de
  reliquias no tienen recordatorio persistente mas alla de los pips de calor de la barra de
  estructura (ui.rs:180-220) y del punto esmeralda en el minimapa cuando la reliquia esta
  activa (`minimap.rs:255-256`). El jugador tiene que recordar timers.
- Los textos de ayuda secundaria (`hud_hold_shift`, descripcion de pasiva) se descubren
  solo pasando el mouse; no hay pista de que existe un tooltip al hover, salvo la costumbre.
- El menu de pausa depende de que el jugador se acuerde de las teclas de cada campeon; no
  muestra la lista de controles actuales. En `Settings` la pestana Controls hace de manual,
  pero no es accesible desde la pausa sin cerrar el menu de pausa (si, desde `Settings` en
  pausa, ver main.rs:872-888).

**Aplicacion a BOBA**:
- **Mostrar, no recordar**: timers de reliquia y oleada en el HUD/minimapa (ver doc 05 y 09);
  indicador visible del `Reinforced Armor` activo sobre la torreta, no solo el color de la
  barra; estado de inhibidor con cuenta regresiva.
- **Tooltips con afordancia**: un pequeno icono de info o subrayado punteado en "P" y en los
  titulos de estado para que se sepa que hay explicacion; en Settings, una linea de ayuda
  contextual bajo cada control (por ejemplo "El modo Toggle permite targetear campeones solo
  al mantener la tecla").
- **Maximo 3 items nuevos a la vez** en cualquier panel de ayuda o tips de carga (ver doc 11).
- **Teclas visibles en la pausa**: listar los bindings actuales de Q/W/E/R, ataque-mover,
  ping wheel y camara, porque es justo el momento en que el jugador olvido una tecla.

**Prioridad**: Media (tiene gran retorno; depende de timers en red para reliquias/oleadas).

---

## 5. Leyes de UX aplicables a BOBA

**Que hacen los grandes**: traducen principios de psicologia en reglas de diseño simples.
Jon Yablonski las recopila en *Laws of UX* (2a ed., O'Reilly, 2024) y en
<https://lawsofux.com>. Las mas relevantes para BOBA:

| Ley | Idea central | Uso concreto en BOBA |
|---|---|---|
| Fitts | El tiempo para alcanzar un blanco depende de su distancia y tamano; blancos grandes y cercanos son mas rapidos | Botones de al menos 40-44 px de alto en menus, 36 px minimo en filas de ajustes; en HUD las acciones criticas no van pegadas a bordes opuestos. WCAG 2.5.8 pide 24x24 CSS px como minimo absoluto; en BOBA hay botones de 40 px y chips/controles mas chicos que conviene medir. |
| Hick / Choice Overload | Mas opciones = mas tiempo de decision; el exceso de opciones paraliza | Home con 3-4 decisiones primarias; HostSetup no muestra todas las reglas a la vez; lobby con un foco claro (elegir campeon / ready), no 10 cartas con igual peso. |
| Doherty | Feedback < 400 ms para mantener la atencion | Ver seccion 2: estados pressed, "Buscando...", "Conectando...". |
| Miller / Working Memory / Chunking | La memoria de trabajo maneja pocos elementos; agrupar ayuda | Agrupar ajustes por pestana, HUD por bloques (retrato+stats / hechizos / barras), muerte en recap agrupado por fuente (ya se hace). |
| Tesler | La complejidad se conserva; hay que moverla al sistema | Lo complicado (timers, cálculo de heat, net), lo absorbe el HUD; el jugador no deberia calcular cuando vuelve la reliquia. |
| Jakob | Los usuarios esperan que otras interfaces se comporten como las que ya conocen | Esc = volver/cerrar, Enter = confirmar, flechas = mover foco, Tab = scoreboard en partida; botones a la derecha/inferior para confirmar, izquierda para cancelar. |
| Von Restorff | Lo que se aisla visualmente se recuerda mas | Reservar `GOLD_TEXT` y `BRONZE_HI` para el foco y la accion primaria; no saturar de dorado el HUD. La alerta de ataque-move en rojo ya aisla bien; sumarle icono. |
| Serial Position / Peak-End | Se recuerda el principio, el final y el momento mas intenso | Cuidar el arranque (Home/Lobby) y el final de partida (pantalla de outcome, death recap). El outcome hoy tiene un solo boton clicke-only: es el ultimo recuerdo de la sesion y puede ser mas claro y accesible. |
| Goal-Gradient / Zeigarnik | El progreso visible motiva; lo incompleto se recuerda | Barra de carga/escaneo, cuenta regresiva de respawn (ya existe), timer de ready en lobby, indicador de votos de surrender (parcial). |
| Aesthetic-Usability | Lo lindo se percibe mas usable y se le perdona mas | La paleta de BOBA es coherente y le da identidad; cuidado con que la estetica tape problemas reales (ver seccion 6). |
| Postel | Ser tolerante con la entrada, estricto con la salida | Aceptar IP sin puerto o con espacios; normalizar puerto; no romper con mayusculas; pero validar antes de lanzar y mostrar error claro. |
| Occam | La solucion simple suele ser mejor | Ante una duda de UI, preferir un boton/toggle mas simple antes que un modal nuevo. |

**Aplicacion a BOBA**: usar esta tabla en revisiones de UI y como base de tests de usabilidad
con 30-60 s por tarea (por ejemplo: "entra a una partida offline y usa tu habilidad Q" o
"unite a una partida LAN de un amigo").

**Prioridad**: Media (guia de diseño; costo cero).

---

## 6. La estetica se percibe como usabilidad (y sesga los tests)

**Que hacen los grandes**: saben que una interfaz atractiva genera confianza y tolerancia al
error, pero no la usan para tapar problemas. Kate Moran (NN/g, "The Aesthetic-Usability
Effect", 2024-02-03) describe que los usuarios perciben interfaces atractivas como mas
usables, toleran mejor errores menores y hasta creen que problemas de usabilidad no existen.
El riesgo es que quien diseña o testea confunde "se ve bien" con "funciona bien"; hay que
medir tareas reales y no solo impresiones.

**Evidencia y aplicacion a BOBA**:
- La identidad visual de BOBA (piedra `STONE_BG`, bronce `BRONZE`, pergamino, oro `GOLD_TEXT`,
  tipografia con mipmaps) es un activo: da caracter y hace que el juego no se vea generico.
  Mantenerla tambien en pantallas nuevas (outcome, scoreboard, recap) para no romper el
  "mundo" (ver Sakurai y la charla de The Division/LoL client en Fuentes).
- **Riesgo**: el tema oscuro y de bajo contraste puede sentirse "atmosferico" mientras
  vuelve ilegibles textos de 12 px (por ejemplo `Color::rgb(112, 106, 98)` sobre
  `STONE_BG` da ~3.10:1, debajo del 4.5:1 de WCAG AA; ver doc 11 y 12). Un test de
  usabilidad con amigos puede pasar si solo preguntan "te gusta?"; hay que pedirles que
  completen tareas sin ayuda: iniciar sandbox, unirse a LAN, cambiar el tamano de UI, leer
  el cooldown de R, salir de una partida.
- **Principios visuales** (Kelley Gordon, NN/g, 2020-03-01): jerarquia, escala, balance,
  contraste y principios Gestalt (proximidad, similitud, region comun, continuidad,
  cierre). En BOBA:
  - jerarquia: titulo de pantalla > accion primaria > secundaria > notas;
  - escala: usar la tripleta de fuentes 20/36/64 (y 12-15 para HUD) con saltos claros;
  - balance: el HUD actual esta centrado abajo; el banner de partida arriba al centro;
    evitar agregar widgets nuevos en el centro de la pantalla;
  - contraste: medir con la paleta real, no "a ojo";
  - proximidad/region comun: agrupar controles relacionados (pestanas de ajustes, bloques
    de stats) con espacios consistentes (8/12/16/24 px).

**Prioridad**: Alta (accesibilidad y legibilidad; costo bajo una vez definido el sistema).

---

## 7. Las "tres lecturas" y la jerarquia de informacion

**Que hacen los grandes**: Zach Gage ("Designing for Subway Legibility", Three Reads)
propone ordenar la informacion de una escena en capas de lectura:
- **Primera lectura**: que es y que esta pasando (lo central). Debe leerse en < 1 s.
- **Segunda lectura**: detalles clave y reglas contraintuitivas (por ejemplo, un icono de
  estado poco obvio). Nunca debe saturar a la primera.
- **Tercera lectura**: informacion contextual (stats, descripciones), disponible al
  mirar con calma o al hacer hover.
- **Cuarta lectura**: detalles ocultos que se activan a proposito (tooltips, paneles,
  scoreboard, recap).

Gage senala que en juegos como *Slay the Spire* la segunda lectura quedo sobrecargada de
iconos, y pone *Into the Breach* como ejemplo de organizacion clara. Tambien recuerda que
**un menu no debe invadir la primera lectura**: en combate, el HUD no puede tapar al
enemigo, la skillshot o el indicador de peligro.

**Evidencia en BOBA**:
- Primera lectura en partida: campeones, barras de vida, skillshots y el estado "muerto".
  BoBA ya usa el centro despejado y el HUD en bordes; los health bars flotan sobre cada
  unidad (ui.rs:124-350) con barra segmentada, escudo, dano remanente (`trailing_hp`) y
  mana. Es un buen punto de partida.
- Segunda lectura: estados y buffs. Hoy compiten: pips de calor de torreta, frames
  reforzados, estados de ataque-move/TCO/arbusto, barra de casteo, icono de recast y borde
  dorado de input buffer. Conviene fijar un orden de prioridad: **dead/CC > recurso
  (mana/cooldown) > casteo > estado especial > pasiva**.
- Tercera lectura: tooltip de pergamino (`draw_parchment_tooltip`, ui.rs:875), target frame
  (ui.rs:1055), retratos del equipo (ui.rs:950), scoreboard (Tab).
- Cuarta lectura: death recap (`draw_death_recap_drawer`, ui.rs:1129), rueda de ping
  (ui.rs:1333), scoreboard completo.

**Aplicacion a BOBA**:
- Definir para el HUD una **jerarquia de 3 niveles** por posicion y color: critico
  (vida/mana/cooldown/CC/dead), importante (heat, reliquia, timers, estados) y contexto
  (stats, tooltip, portadas). Los nuevos indicadores entran en nivel 2/3, nunca en el 1.
- *Regla de Sakurai ("Clarity vs. Style")*: claridad no es suficiente, tambien importa el
  estilo; pero el estilo (piedra/bronce) no puede reducir contraste ni tamano minimo.
  *"Menus Define Your World"*: los menus tambien comunican el mundo de BOBA; el tema actual
  de piedra y bronce lo hace, no cambiarlo por un look generico en pantallas nuevas.
- *Menos es mas en el centro*: cualquier overlay a pantalla completa (pausa, recap, scoreboard,
  outcome) debe oscurecer el fondo con un velo (`Color::rgba(8, 10, 14, 172)` ya se usa en
  outcome) y cerrarse con la misma tecla que lo abre.
- Aplicar la prueba de las 3 lecturas a capturas de `--screenshot` con 6 campeones y oleada
  completa: si en 1 s no se distingue quien esta muerto, quien castea y donde esta la
  reliquia, la pantalla esta sobrecargada.

**Prioridad**: Alta (concepto rector para doc 09).

---

## 8. Microinteracciones, defaults, confirmaciones y sonido

**Que hacen los grandes**:
- **Microinteracciones** (Alita Kendrick, NN/g, 2018-10-21): cada microinteraccion tiene
  trigger, reglas, feedback y loops/modos; su funcion es comunicar estado y dar caracter
  sin distraer. En juegos, hover, click, toggle y transicion son microinteracciones de UI.
- **Defaults** (Jakob Nielsen, NN/g, 2005-09-25): la mayoria de los jugadores no cambia los
  valores por defecto; hay que elegirlos bien, hacerlos visibles, permitir volver a ellos y
  no usarlos para manipular.
- **Confirmaciones** (Jakob Nielsen, NN/g, 2018-02-18): sirven para acciones costosas o
  irreversibles; si se usan para todo, el jugador aprende a confirmar en automatico. Las
  etiquetas deben decir la accion concreta ("Salir de la partida", "Restablecer"), no
  "OK/Cancelar" genericos. Si la accion se puede deshacer, mejor Undo que confirmacion.
- **Errores** (Tim Neusesser y Evan Sunwall, NN/g, 2023-05-14): mensaje en lenguaje llano,
  sin codigos, indicar el problema exacto, ofrecer solucion, ubicarlo cerca del campo o
  accion que fallo, no culpar al usuario y conservar lo que escribio.
- **Sonido de UI** (Jonathan Bell, GDC 2025, "What Was That Noise"): el audio de interfaz
  tiene que ser funcional, facil de entender y con caracter; se disena con intencion, no
  como decoracion.

**Evidencia en BOBA**:
- `draw_button` solo distingue hover; no hay estado pressed, focus ni disabled. Los
  toggles son botones que cambian texto/color (por ejemplo `on_off(fill_bots)` en
  screens.rs:1965).
- `settings.keys.set` (settings.rs:246-254) resuelve conflictos borrando el binding
  anterior sin avisar; el jugador puede quedarse sin una tecla y no entender por que.
- Defaults: `ui_scale_pct = 100`, `minimap_scale_pct = 100`, `cursor_scale_pct = 100`,
  FPS 120, vsync off, borderless off, `fill_bots = true` en host, `allow_champion_swap` y
  `allow_team_swap` off. Son buenos defaults en general; el de UI scale al 100% puede dar
  textos chicos en 720p (ver docs 09 y 11).
- Confirmaciones: `draw_leave_confirm` existe para salir de partida (screens.rs:2309); el
  boton Salir del menu principal (`nav_quit`) cierra el juego de inmediato (main.rs:673);
  `SetExitKey(KEY_NULL)` (main.rs:397) desactiva el cierre por Esc de la ventana, asi que
  el unico camino es el boton.
- Errores: los mensajes de red se dibujan centrados en una linea de 13.5-14.5 px
  (screens.rs:792, 978, 1104) y no hacen wrap; si el texto es largo (IP + error) puede
  desbordar o quedar ilegible.
- Sonido: `audio.play_ui` se llama en pocos lugares (cerrar ajustes en menu e ingame,
  acciones de lobby y confirmacion de salida); el resto de botones no suena. No hay sonido
  de hover.
- Falta feedback de guardado: el pie `SAVE & CLOSE` guarda y cierra, pero no hay
  confirmacion intermedia; si falla la escritura a disco (por permisos o por directorio de
  trabajo), el jugador no se entera.

**Aplicacion a BOBA**:
- Agregar a `draw_button` un estado pressed (offset de 1 px o borde interno) y un estado
  deshabilitado real (fondo mas plano, texto atenuado, cursor normal, sin hover), con una
  variante `draw_button_ex` que reciba `focused`, `disabled` y `pressed` sin romper la firma
  actual.
- Sonidos de UI reutilizando `SfxId::UiClick`, `UiConfirm`, `UiCancel`: hover muy sutil
  (opcional y con volumen propio, ya existe `ui_ping_vol`), click siempre en acciones,
  error con sonido suave, sin saturar. Bajo `--mute` y `--screenshot` no suenan (ya esta
  previsto).
- Quit del menu principal: confirmacion solo si hay una partida en curso (no aplica en
  Home), o mejor un "Salir" que pida confirmacion simple ("Salir del juego" / "Cancelar").
- Reset de ajustes: pedir confirmacion con etiqueta explicita y decir que se restablece
  ("Restablecer controles" vs "Restablecer todos los ajustes").
- Mensajes de error: helper `draw_inline_error` con wrap, ancho maximo del panel, icono
  de alerta y texto `Color::rgb(255, 112, 98)`; ubicarlo debajo del campo o boton que fallo,
  no al pie generico. En `HostSetup`, validar el puerto al escribir (rango 1-65535) y
  mostrar "Puerto invalido: usa 1-65535" en vez de `unwrap_or(DEFAULT_PORT)`.
- Mostrar "Guardado" en el pie de ajustes durante ~1 s o marcar con un tilde; si
  `fs::write` falla, mostrar error con la ruta y sugerencia ("no se pudo guardar
  boba_settings.cfg: revisa permisos").
- Definir **defaults intocables** por modo y documentarlos en el README del cliente; al
  restablecer, volver exactamente a esos valores (hoy `RESET DEFAULTS` no toca volumen,
  UI scale, minimapa ni graficos, y el nombre engana).

**Prioridad**: Alta (estados de boton, errores y reset; esfuerzo bajo/medio).

---

## 9. Libros y referencias que leen los diseñadores de juegos

**Que hacen los grandes**: combinan libros de interaccion/psicologia con libros especificos
de diseño de juegos y charlas post-mortem. La tabla resume que aporta cada uno y donde se
usa en estos documentos.

| Fuente | Aporte principal | Uso en BOBA |
|---|---|---|
| Don Norman, *The Design of Everyday Things* (rev. 2013) | Affordances, signifiers, feedback, mapping, constraints, modelos conceptuales; distinguir slips de mistakes | Botones que parecen botones, toggles que muestran su estado, foco visible, explicar controles sin manual (docs 09, 10, 11) |
| Steve Krug, *Don't Make Me Think, Revisited* (3a ed., 2014) | La pagina/pantalla debe ser autoexplicativa; escaneo visual; "satisficing"; convenciones; test de tronco; tests de usabilidad baratos | Home y Lobby autoexplicativos; no inventar convenciones raras; tests con 3-5 amigos por tarea (docs 10, 12) |
| Celia Hodent, *The Gamer's Brain* (2017) y *The Psychology of Video Games* (2020) | Percepcion, atencion, memoria, motivacion, onboarding; UX research aplicado a juegos | Carga cognitiva, onboarding de 3 items, 5+/-2 en memoria de trabajo, tips contextuales (docs 08 y 11) |
| Katherine Isbister y Celia Hodent (eds.), *Game Usability* (2a ed., 2022) | Practicas de la industria: playtests, metodos, analitica, UX en produccion | Plan de pruebas de usabilidad y metricas de UI (docs 11, 12) |
| Jesse Schell, *The Art of Game Design: A Book of Lenses* (3a ed., 2019) | Cientos de "lentes" para revisar un juego desde distintos angulos | Revision de UI con preguntas: que ve el jugador, que recuerda, que siente, que puede hacer (docs 08, 11) |
| Scott Rogers, *Level Up! The Guide to Great Video Game Design* (3a ed., 2024) | Guia practica de diseño de juegos con enfasis en menus, HUD y flujo de pantallas | Convenciones de menus y HUD; control de flujo (docs 09, 10) |
| Jon Yablonski, *Laws of UX* (2a ed., 2024) | Leyes de psicologia aplicadas a UX (Fitts, Hick, Miller, Doherty, etc.) | Seccion 5 y revisiones de interaccion |
| Alan Cooper et al., *About Face 4* (2014) | Diseño orientado a objetivos, personas, escenarios, comportamiento | Definir objetivos por pantalla (jugar rapido, hostear sin friccion, ajustar sin perder progreso) antes de agregar controles |
| Tynan Sylvester, *Designing Games* (2013) | Ingenieria de experiencias: la experiencia es el producto; comunicar reglas y modelos mentales | Interfaz como canal de comunicacion de reglas (timers, estados, feedback) |
| Steve Swink, *Game Feel* (2008; 2a ed. Routledge) | Sensacion de control en tiempo real, respuesta input->output, "juice" | Respuesta inmediata de botones, sliders, hover/click, feedback en HUD |
| Susan Weinschenk, *100 Things Every Designer Needs to Know About People* (2a ed., 2020) | Breves hallazgos de psicologia cognitiva y conducta | Atencion, memoria, motivacion, sesgos en tests (docs 08, 11) |
| Adam Wathan y Steve Schoger, *Refactoring UI* (2018) | Tacticas visuales: jerarquia, escala, espaciado, color, contraste, bordes, estados vacios | Sistema visual de BOBA, jerarquia de botones, contraste de paleta (docs 09, 11) |
| Matthew Butterick, *Practical Typography* (online) | Tamano de cuerpo, interlineado, longitud de linea, fuentes, mayusculas, alineacion | Tipografia de HUD, tooltips, errores y textos largos; evitar mayusculas y lineas largas (docs 09, 11) |
| Raph Koster, *A Theory of Fun for Game Design* (2a ed., 2013) | Aprender patrones es la fuente de diversion | Incluir en onboarding solo lo que ayude a formar el patron correcto (doc 11) |

**Charlas y videos recomendados** (los metadatos y descripciones estan verificados en
`FUENTES-ui.md`):
- Derek Sakamoto, *Hearthstone: How to Create an Immersive User Interface* (GDC 2015).
- Masahiro Sakurai, *Clarity vs. Style* y *Menus Define Your World* (2022-2023).
- Christian Savoie, *Lessons Learned Creating UI for The Division* (GDC 2017).
- Laura DeYoung, *League of Legends Client Update* (GDC 2017).
- Steph Chow, *Immersing a Creative World into a Usable UI* (GDC 2018).
- Omer Younas, *Art Direction for AAA UI* (GDC 2018).
- Jonathan Bell, *What Was That Noise: Mastering Creative UI Sound Design with Intention*
  (GDC 2025).
- Game Maker's Toolkit, *The Power of Video Game HUDs* (2021).
- Extra Credits, *Diegetic UI - Realistic, or Distracting?* (2019).
- Dino Ignacio, *Crafting Destruction: The Evolution of the Dead Space User Interface*
  (GDC 2013).

**Prioridad**: Baja (lectura de contexto; no bloquea implementacion).

---

## 10. Checklist de principios UI para BOBA

- [ ] Cada pantalla tiene una accion primaria evidente y el resto se lee como secundaria.
- [ ] Toda accion irreversible pide confirmacion con etiqueta especifica; lo reversible no
      pide confirmacion.
- [ ] Todo boton responde a hover (0.1 s), pressed y click; los deshabilitados se ven y se
      comportan como deshabilitados.
- [ ] Todo error aparece cerca del campo/accion que fallo, en lenguaje llano y con solucion.
- [ ] Toda pantalla se puede abandonar con Esc o boton "Volver" visible.
- [ ] Los textos de cuerpo cumplen contraste 4.5:1; los controles y bordes 3:1.
- [ ] Ningun texto informativo baja de ~13-14 px efectivos a 1080p; el HUD critico no baja
      de 12 px efectivos ni con UI scale al minimo.
- [ ] La info de juego se organiza en 3 lecturas y ningun menu tapa la primera lectura.
- [ ] Los colores nunca son el unico portador de significado (equipo, estado, peligro).
- [ ] El jugador nunca tiene que recordar un timer o un binding que la UI puede mostrar.
- [ ] Los menus y paneles usan el tema piedra/bronce/pergamino y las fuentes existentes.
- [ ] Cada interaccion nueva se prueba con teclado, con UI al 75% y 160%, en ES y EN, y
      con `--screenshot`.

---

## Fuentes

- Alita Kendrick, *10 Usability Heuristics Applied to Video Games* (NN/g, 2019-05-19):
  <https://www.nngroup.com/articles/usability-heuristics-applied-video-games/>
- Jakob Nielsen, *Response Times: The 3 Important Limits* (NN/g, 1993-01-01):
  <https://www.nngroup.com/articles/response-times-3-important-limits/>
- Jakob Nielsen, *Progressive Disclosure* (NN/g, 2006-12-03):
  <https://www.nngroup.com/articles/progressive-disclosure/>
- Kathryn Whitenton, *Minimize Cognitive Load to Maximize Usability* (NN/g, 2013-12-22):
  <https://www.nngroup.com/articles/minimize-cognitive-load/>
- Raluca Budiu, *Memory Recognition and Recall in User Interfaces* (NN/g, 2024-01-15):
  <https://www.nngroup.com/articles/recognition-and-recall/>
- Kate Moran, *The Aesthetic-Usability Effect* (NN/g, 2024-02-03):
  <https://www.nngroup.com/articles/aesthetic-usability-effect/>
- Jakob Nielsen, *Confirmation Dialogs Can Prevent User Errors - If Not Overused* (NN/g,
  2018-02-18): <https://www.nngroup.com/articles/confirmation-dialog/>
- Tim Neusesser y Evan Sunwall, *Error-Message Guidelines* (NN/g, 2023-05-14):
  <https://www.nngroup.com/articles/error-message-guidelines/>
- Alita Kendrick, *Microinteractions in User Experience* (NN/g, 2018-10-21):
  <https://www.nngroup.com/articles/microinteractions/>
- Jakob Nielsen, *The Power of Defaults* (NN/g, 2005-09-25):
  <https://www.nngroup.com/articles/the-power-of-defaults/>
- Raluca Budiu, *Fitts's Law and Its Applications in UX* (NN/g, 2022-07-31):
  <https://www.nngroup.com/articles/fitts-law/>
- Kelley Gordon, *5 Principles of Visual Design in UX* (NN/g, 2020-03-01):
  <https://www.nngroup.com/articles/principles-visual-design/>
- Jon Yablonski, *Laws of UX* (2a ed., O'Reilly, 2024): <https://lawsofux.com/> y
  <https://www.oreilly.com/library/view/laws-of-ux/9781098146962/>
- Zach Gage, *Designing for Subway Legibility* (Three Reads):
  <http://stfj.net/DesigningForSubwayLegibility/> (el servidor bloquea bots; consultado via
  <https://web.archive.org/web/2023/http://stfj.net/DesigningForSubwayLegibility/>)
- Masahiro Sakurai, *Clarity vs. Style* (2022-09-27): <https://youtu.be/UjW_TTNtXEM>
- Masahiro Sakurai, *Menus Define Your World* (2023-05-27): <https://youtu.be/pivfg2DrFfY>
- Derek Sakamoto, *Hearthstone: How to Create an Immersive User Interface* (GDC 2015):
  <https://youtu.be/axkPXCNjOh8>
- Christian Savoie, *Lessons Learned Creating UI for The Division* (GDC 2017):
  <https://youtu.be/H1MLtML0np0>
- Laura DeYoung, *League of Legends Client Update* (GDC 2017): <https://youtu.be/GB5GO9C5z4U>
- Steph Chow, *Immersing a Creative World into a Usable UI* (GDC 2018):
  <https://youtu.be/ONYmBBZiBj8>
- Omer Younas, *Art Direction for AAA UI* (GDC 2018): <https://youtu.be/kjbxxbmJCh0>
- Jonathan Bell, *What Was That Noise: Mastering Creative UI Sound Design with Intention*
  (GDC 2025): <https://youtu.be/13jP9am-MK8>
- Game Maker's Toolkit, *The Power of Video Game HUDs* (2021): <https://youtu.be/4Bv45aPMGyI>
- Extra Credits, *Diegetic UI - Realistic, or Distracting?* (2019):
  <https://youtu.be/-auyB19Mc6U>
- Dino Ignacio, *Crafting Destruction: The Evolution of the Dead Space User Interface*
  (GDC 2013): <https://youtu.be/pXGWJRV1Zoc>
- Bibliografia completa de libros y articulos en [`FUENTES-ui.md`](FUENTES-ui.md).
