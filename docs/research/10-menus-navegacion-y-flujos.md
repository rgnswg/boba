# 10 - Menus, navegacion y flujos

Los menus de BOBA son el primer contacto con el juego y el lugar donde mas se rompen las
expectativas: un jugador que no entiende como hostear, como unirse a una LAN o como volver
atras se va antes de ver un solo campeon. Este documento mapea los flujos actuales
(`screens.rs`, `main.rs`, `settings.rs`) contra lo que hacen los grandes en menus de PC y
juegos multijugador, y propone decisiones concretas.

La fuente de verdad del flujo es el codigo al 2026-12-29; las lineas citadas pueden
moverse con cambios futuros.

---

## 1. Mapa actual de pantallas y flujos

**Que hacen los grandes**: diseñan el flujo como un grafo con una ruta feliz clara y una
salida por cada nodo (NN/g heuristica 3; XAG 112 "persistent way back"; Sakurai, *Menus
Define Your World*). Los menus no son solo navegacion: venden el tono del juego.

**Flujo real de BOBA** (estado `AppScreen` en `main.rs`):

```
Home (draw_main_menu -> MenuSubView::Home)
  |- Jugar      -> MenuSubView::ServerBrowser -> [JoinAddr] -> Lobby (online)
  |- Hostear    -> MenuSubView::HostSetup -> [HostMatch] -> Lobby (host, servidor embebido)
  |- Sandbox    -> InGame local (sin lobby)
  |- Ajustes    -> modal draw_settings_modal (sobre Home)
  |- Salir      -> should_quit = true (inmediato)
  `- Selector de idioma (arriba a la derecha; con <= 2 idiomas cicla)

ServerBrowser: lista LAN (max 5) + IP directa + chips de recientes + Back + Scan LAN
HostSetup: nombre de servidor (+ boton "NEXT") + puerto + Fill bots + reglas + Back + Create

Lobby (draw_lobby_screen): columnas Blue/Red, carta de campeon, 10 cartas, Switch Team,
  botones de host (Fill bots / Champ swap / Team swap), Ready, Leave (inmediato),
  header con nombre del servidor / "Connecting to ..." / ping

InGame: HUD + pausa (Esc) -> Resume / Settings / Change Champion / Switch Team / Surrender /
  Main Menu (-> draw_leave_confirm) ; Tab scoreboard; F2 bots (local); F3 debug; F11 borderless
Outcome: Victory/Defeat + score + Return to Main Menu (solo click)
```

**Problemas estructurales del mapa**:
- **Salir del submenu**: `Back` existe como boton, pero `Esc` solo cierra Ajustes en Home
  (main.rs:678-680). En `ServerBrowser` y `HostSetup`, `Esc` no hace nada: el jugador que
  usa teclado queda atrapado salvo que haga click en Back.
- **Cancelar conexion**: en `Lobby`, si `connecting_to` esta activo, el boton `Leave`
  existe, pero no hay un "Cancelar" explicito en el header ni un estado de error dentro de
  la misma zona; el error de red aparece como `status_error` de vuelta en Home
  (main.rs:727-728) o como `err_connection_lost` (main.rs:1380).
- **Menu principal sin pausa ni confirmacion**: `Quit` corta el proceso de inmediato; como
  `SetExitKey(KEY_NULL)` (main.rs:397) desactiva el cierre de ventana por defecto, el boton
  es el unico camino de salida en Home (F11 alterna borderless, no cierra).
- **Ajustes como modal**: se abre encima de Home; en partida se abre desde la pausa. No
  existe un boton de Ajustes dentro de Lobby ni en el outcome; en Lobby se llega solo
  saliendo. Si el jugador quiere bajar el volumen o cambiar UI scale en el lobby, tiene que
  abandonar.
- **Outcome**: solo mouse; no hay `Enter`/`Esc` para volver, aunque es el momento natural
  para "Enter = continuar".

**Aplicacion a BOBA**: dibujar el flujo en un diagrama y agregar a cada pantalla: (a) salida
con Esc/Back visible, (b) accion primaria unica, (c) estado de carga/error propio, (d) boton
de Ajustes accesible en Lobby (o al menos engranaje en el header) sin salir de la sala.

**Prioridad**: Alta (Esc/Back y ajustes en lobby: esfuerzo bajo).

---

## 2. Profundidad, defecto y divulgacion progresiva

**Que hacen los grandes**: reducen la decision inicial y esconden lo avanzado detras de
una progresion obvia (Nielsen, *Progressive Disclosure*, 2006; *The Power of Defaults*,
2005). Un buen default hace que el 80% de los jugadores nunca necesite abrir la segunda
capa. Las charlas de *The Division* (Christian Savoie, GDC 2017) y *Hearthstone* (Derek
Sakamoto, GDC 2015) muestran que la interfaz puede ser rica en detalle sin abrumar si la
jerarquia y el acceso progresivo estan bien resueltos.

**Evidencia en BOBA**:
- **Home**: cinco acciones en la misma columna, con colores distintos (azul, verde, marron,
  gris, rojo). No hay texto que explique que hace cada una ni cual es la recomendada. Un
  jugador nuevo no sabe si "Jugar" busca partida LAN, si necesita hostear, o que "Sandbox"
  es la practica offline.
- **Defaults utiles**: `direct_addr = "127.0.0.1:7778"` precargado; `host_server_name`
  toma el primer nombre por defecto del locale; `host_port_str = DEFAULT_PORT`;
  `host_fill_bots = true`; `allow_champion_swap`/`allow_team_swap` apagados. El idioma por
  defecto es `Language::En` (i18n/mod.rs:11-13), no el locale del sistema.
- **ServerBrowser**: al entrar se dispara `MainMenuAction::ScanLan` (screens.rs:763-765) y
  la etiqueta `browser_scanning` queda fija; la lista muestra `lan_servers.iter().take(5)`
  (screens.rs:861), sin scroll ni paginacion. Si hay 6+ servidores en la LAN, los ultimos
  no existen para el jugador. El estado vacio es una sola linea centrada de 14.5 px
  (`browser_no_servers`: "No LAN servers detected yet. Host one or use Direct IP below.")
  que sugiere hostear o usar IP directa, pero no ofrece botones clicables ni distingue si
  el escaneo ya termino.
- **HostSetup**: muestra nombre, boton `"NEXT"` (hardcodeado, 78x? alto), puerto, toggle de
  bots, dos toggles de reglas y `Create Lobby`. Para un jugador nuevo, "NEXT" no comunica
  que rota nombres de servidor; "Champion swap" y "Team swap" parecen opciones normales
  pero son reglas de partida.
- **Lobby**: 10 cartas de campeon en una barra horizontal (cada una con nombre y tag
  `Kit completo`/`Kit basico`), una tarjeta de info con pasiva y Q/W/E/R, columnas de equipo
  y 5 botones. Es bastante informacion, pero esta agrupada por region (equipos, campeon,
  acciones). Los botones de host estan siempre visibles, aunque el invitado no pueda usarlos.
- **Ajustes**: 5 pestanas (Graphics/UI/Audio/Controls/Gameplay) con 4-6 controles cada una;
  el `RESET DEFAULTS` solo aparece en Controls y resetea controles + cast modes, no el resto.

**Aplicacion a BOBA**:
- **Home en dos grupos**: "Multijugador" (Jugar / Hostear) y "Practicar" (Sandbox), con una
  linea de subtitulo por boton ("Unirse a una partida LAN", "Crear una sala", "Entrenar
  contra bots sin conexion"). Ajustes y Salir como acciones secundarias mas chicas. Esto
  reduce la ambiguedad sin agregar pantallas.
- **Browser**: (a) mostrar contador y estado real de escaneo ("Buscando en la red local..."
  con spinner o timestamp); (b) si hay mas de 5 servidores, scroll con rueda/flechas o lista
  paginada; (c) convertir el texto de estado vacio en dos botones ("Actualizar" y "Hostear
  una sala") ademas de la sugerencia actual; (d) mantener IP directa + recientes (si hay,
  chips de 26 px de alto: agrandar a >= 32 px).
- **HostSetup**: renombrar `"NEXT"` a una etiqueta localizada (`loc.host_next_name`, ES:
  "OTRO NOMBRE" o "SIGUIENTE NOMBRE"); mover las reglas de intercambio a una seccion
  "Reglas avanzadas" colapsada por defecto, con explicacion de una linea. No hay que perder
  que existan: `ServerOptions` ya las modela.
- **Lobby**: para no-host, ocultar o mostrar deshabilitados con candado y tooltip ("Solo el
  host puede cambiar esto") en vez de botones activos que no responden (ver seccion 3).
  Poner el boton de Ajustes (engranaje) en el header del lobby.
- **Defaults visibles y restaurables**: en Ajustes, mostrar el valor por defecto junto a
  cada slider/toggle en tooltip o como marca; un boton "Restablecer esta pestana" y otro
  "Restablecer todo" con confirmacion y alcance explicito.
- **Idioma inicial**: evaluar detectar el locale del SO en el primer arranque (si no hay
  `boba_settings.cfg`) y guardar la eleccion del jugador; hoy el default es EN y el selector
  cicla con 2 idiomas, lo cual es facil de descubrir pero no escala a 3+ (el dropdown ya
  existe para >2).

**Prioridad**: Alta (Home, browser y lobby: esfuerzo bajo/medio).

---

## 3. Consistencia, affordances y estados de boton

**Que hacen los grandes**: usan un sistema de componentes (boton, toggle, slider, campo de
texto, pestana, card) con estados claros: normal, hover, pressed, focus, disabled,
selected. XAG 113 (UI focus handling) pide un foco "highly visible" que combine borde,
relleno y cambios de tamano/peso/color; no alcanza con un tinte sutil. La charla de Natalia
Rebrova (*Building a Unified Cross-Project UI Framework*, GDC 2019) trata justamente de
evitar inconsistencias entre patrones visuales y de interaccion. Las "dark patterns" (Anisa
Sanusi, GDC 2017) recuerdan que un buen UX puede volverse malo si la UI engana: un boton
que parece activo y no hace nada es una micro-decepcion.

**Evidencia en BOBA**:
- `draw_button` (screens.rs:577) implementa solo dos estados: normal y hover (cambia fondo
  +24 por canal, borde `BRONZE` -> `BRONZE_HI`, texto -> `GOLD_TEXT`). No hay pressed,
  focus ni disabled. Todos los botones devuelven `hovered && clicked`, o sea que se activan
  en `IsMouseButtonPressed` (mouse down), no en mouse up.
- Los toggles (sonido, bots, cast mode, etc.) son el mismo `draw_button` con etiqueta/color
  que cambia (`ON/OFF`, `Toggle/Hold`, colores verde/marron). No hay un control de switch
  con forma distinta; el estado se comunica por texto y color (bien que haya texto, pero el
  control no "parece" un toggle hasta leerlo).
- **Falsa afordancia en Lobby**: los tres botones de host se dibujan con los mismos colores
  y hover que el resto, pero para el invitado `host_clicked = clicked && settings_host`
  (screens.rs:1962) hace que el click no haga nada. El jugador invitado recibe hover, ve el
  boton "ON/OFF" y cree que puede cambiar la regla; al hacer click no pasa nada. Es el
  ejemplo mas claro de boton sin estado disabled.
- **Champion cards**: `draw_champion_card` (screens.rs:2421+) si tiene `enabled` y hover,
  y oscurece la carta bloqueada (`DrawRectangle` con alfa 140), pero no hay tooltip de por
  que esta bloqueada (el texto `picker_locked` explica el global, no la carta).
- **Cards de lobby**: todas las cartas de campeon del lobby se dibujan con `enabled = true`
  (screens.rs:1951), lo cual es correcto porque siempre se puede elegir campeon.
- **Pestanas de Ajustes**: no hay indicador de foco de teclado; el estado activo se ve por
  color de fondo/borde (revisar contraste de la pestana activa vs inactiva).
- **Estilos de boton inconsistentes**: `draw_button` recibe un `accent` distinto por
  llamada (`Color::rgb(42,74,110)`, `46,86,54`, etc.) y tamanos de letra variables
  (12.5-17.5 px). No hay una escala de jerarquia (primario/secundario/peligro) centralizada.
- **Etiquetas hardcodeadas**: `"NEXT"` (screens.rs:1038), `"Toggle"`/`"Hold"`
  (screens.rs:1578), `"SMART"/"IND"/"CLICK"` (settings.rs:68-70) y el fallback
  `"BOBA 3v3 ARAM"` (screens.rs:1866) rompen la consistencia de idioma en ES.

**Aplicacion a BOBA**:
- **API de boton con estados**: extender `draw_button` a
  `draw_button_ex(fonts, rect, label, style, state, mouse, clicked)` con
  `ButtonState { Normal, Hover, Pressed, Focused, Disabled }` y
  `ButtonStyle { Primary, Secondary, Danger, Ghost }`; mantener `draw_button` como wrapper
  para no tocar las ~80 llamadas actuales de golpe. Reglas:
  - `Focused`: borde `GOLD_TEXT` de 2 px + fondo aclarado + texto `GOLD_TEXT` + un pequeno
    indicador (rombo/barra) a la izquierda; tiene que verse en una captura.
  - `Pressed`: fondo oscurecido -12 y texto/offset 1 px hacia abajo.
  - `Disabled`: sin hover, borde `rgb(82,74,66)`, texto `rgb(138,132,124)` (o + claro si
    se usa como info), y opcionalmente icono de candado.
- **Toggle real**: dibujar un track + perilla (o un checkbox con tilde) y mantener el texto
  de estado al lado; el color deja de ser el unico portador.
- **Lobby host-only**: deshabilitar con intencion. Mostrar el estado actual ("Bots: SI") en
  un chip read-only y un candado con tooltip si no sos host; para el host, el mismo chip es
  un boton. Alternativa: ocultar del todo los controles de host al invitado y mostrar solo
  "Reglas: Bots SI / Cambio de campeon NO / Cambio de equipo NO". Lo importante es que no
  parezca clickeable si no lo es.
- **Centralizar estilos**: definir constantes de color para Primary (verde/azul), Secondary
  (piedra), Danger (rojo) y un tamano tipografico por tipo; reemplazar los `Color::rgb(...)`
  ad-hoc de botones por esas constantes.
- **Consistencia de texto**: todo string visible sale de `Locale`; los tags de casteo
  (`SMART/IND/CLICK`) pueden quedar como abreviaturas cortas en tooltip, pero la etiqueta
  completa ("Smartcast", "Con indicador", "Dos clics") debe estar en el locale.

**Prioridad**: Alta (disabled de host y estados de boton; esfuerzo bajo/medio).

---

## 4. Teclado, gamepad, foco y navegacion

**Que hacen los grandes**: garantizan que toda la UI sea navegable sin mouse. XAG 112
(UI navigation) pide: orden logico y consistente, soporte de multiples entradas (teclado y
control digital como minimo), orden de foco que siga el diseño visual, looping al final de
la lista, camino persistente de vuelta, y que el escalado no rompa el orden. XAG 113 pide
foco visible y que los modales atrapen el foco y lo muevan al abrirse. WCAG 2.2 AA incluye
1.4.4 (texto al 200%), 2.1.1 (teclado, nivel A), 2.4.7 (foco visible, AA), 2.4.11 (foco no
obscurecido, AA) y 2.5.8 (tamano de objetivo minimo 24x24, AA). GAG (Basic) lista remapeo
de controles, controles por teclado y navegacion completa.

**Evidencia en BOBA**:
- Todos los menus resuelven clicks con `IsMouseButtonPressed(MOUSE_BUTTON_LEFT)` en
  `draw_main_menu`/browser/host (screens.rs:628), `draw_settings_modal` (1158),
  `draw_lobby_screen` (1852), `draw_pause_menu` (2185), `draw_surrender_panel` (2257),
  `draw_leave_confirm` (2313), `draw_champion_picker` (2361) y `draw_outcome` (2474).
- Los unicos controles de teclado de UI son: edicion de campos de texto (ASCII, Ctrl+A/C/X/V,
  Home/End, flechas, Enter en `poll_text_input`, screens.rs:204-307), captura de teclas en
  Controls (Esc cancela, Backspace/Delete desasigna, `GetKeyPressed`, screens.rs:1185-1213),
  y los atajos de partida (Tab, F2, F3, F11, Esc para pausa/cerrar overlays, main.rs:678-680
  y 872-888). No hay navegacion con flechas/Tab entre botones ni activacion con Enter/Espacio.
- No existe ningun uso de `IsGamepad*`/`Gamepad` en el cliente: sin mando.
- El foco de campos de texto se marca con `field_border` y caret; es el unico "foco" que
  existe, y solo se llega a el con click.
- El modal de Ajustes no atrapa foco porque no hay foco; se cierra con Esc o `SAVE & CLOSE`.
  El texto de ayuda en Controls dice como reasignar, pero no hay pista de que Esc cierre.
- Los botones de 26-44 px de alto cumplen el minimo de 24x24 de WCAG 2.5.8 en su mayoria,
  pero los chips de servidores recientes miden 26 px de alto con texto de 12.5 px (limite);
  los botones de 30 px (`Join` en browser, 86x30) y las teclas de keybind (96x28) son
  chicos para Fitts, sobre todo a UI scale bajo.

**Aplicacion a BOBA** (sin cambiar a un framework de UI, compatible con immediate mode):
- **Modelo de foco simple por pantalla**: un `u16 focus_idx` y una lista ordenada de
  elementos focusables por pantalla (definida en el codigo de dibujo, en el mismo orden
  visual). Cada frame:
  1. al abrir una pantalla/modal, `focus_idx` arranca en la accion primaria (o en el
     primer control si es un formulario);
  2. `Up/Down/Left/Right` (y `W/S/A/D` si no se esta escribiendo) mueven el foco con
     wrapping;
  3. `Enter`/`Space` activan; `Esc` vuelve/cancela (y cierra modales);
  4. `Tab`/`Shift+Tab` mueven entre campos/controles en Ajustes; en partida `Tab` sigue
     siendo scoreboard.
- **Foco visible**: `Focused` segun XAG 113 (borde `GOLD_TEXT` 2 px, fondo aclarado, texto
  `GOLD_TEXT`, indicador lateral). Nunca depender solo del hover del mouse; al mover el
  mouse, el foco puede seguir al elemento bajo el cursor para que ambos mundos convivan.
- **Modales**: al abrir Ajustes/Pausa/Leave confirm/Picker/Outcome, foco inicial en la
  accion segura (Cancelar en confirmaciones destructivas, Resume en pausa, Save & Close en
  ajustes) o en la primaria (Picker: carta actual; Outcome: Return). Esc cierra/cancela
  (ya existe para pausa/leave confirm/picker; agregar para outcome).
- **Loops y camino de vuelta**: en Home, Down desde Salir vuelve a Jugar; en ServerBrowser,
  Esc = Back; en HostSetup, Esc = Back (si hay cambios, no hace falta confirmar: nada se
  guarda hasta Create); en Lobby, Esc no deberia abandonar sin confirmar si sos host con
  jugadores, o al menos mostrar "Leave lobby?" con confirmacion (ver seccion 5).
- **Slider con teclado**: cuando el foco esta en un slider, `Left/Right` ajustan de a 5
  (mismo paso que el drag) y `Home/End` van a min/max; hoy `draw_pct_slider` solo reacciona
  a mouse.
- **Keybinds**: al capturar una tecla, si ya esta asignada a otra accion, mostrar aviso
  ("Shift ya estaba en [X]; se desasigno") en vez de borrarla en silencio (settings.rs:246-254).
  Permitir `Esc` cancelar (ya hace) y `Backspace/Delete` limpiar (ya hace).
- **Mando (opcional, fase posterior)**: Raylib expone `IsGamepadAvailable`/`GetGamepadAxisMovement`;
  mapear D-pad/stick a foco, A=activar, B=volver. No es necesario para el MVP de PC, pero
  el modelo de foco con indice deja la puerta abierta con costo bajo.
- **Objetivos tactiles**: subir a >= 32 px los chips recientes y botones de 28-30 px;
  mantener 40-44 px para acciones primarias.

**Prioridad**: Alta (teclado + foco visible; esfuerzo medio, el mayor retorno de accesibilidad
del cliente). Mando: Baja/Media.

---

## 5. Prevencion de errores, confirmaciones y mensajes

**Que hacen los grandes**: previenen el error antes de que ocurra y reservan las
confirmaciones para acciones costosas o irreversibles (NN/g, *Confirmation Dialogs*, 2018;
heuristica 5). Cuando hay error, lo explican en lenguaje llano, cerca del origen, con una
solucion concreta y sin perder lo que el usuario escribio (NN/g *Error-Message Guidelines*,
2023). XAG 115 (Error messages) agrega: errores claramente descritos, visualmente
distintos, enfatizar la ubicacion del error y permitir revisar/deshacer/reiniciar cambios
destructivos; evitar confirmaciones por "mantener presionado". Ben Lewis-Evans (*To Err is
to Play*, GDC 2018) estudia como el error humano se puede prevenir o incluso usar como
parte del diseño.

**Evidencia en BOBA**:
- **Bien**: existe `draw_leave_confirm` (screens.rs:2309) para salir de una partida en
  curso, con texto distinto online/local y botones Cancelar/Confirmar; `SetExitKey(KEY_NULL)`
  evita cierres accidentales de ventana; el servidor rechaza nombres vacios o puertos
  invalidos con un error (ver `EmbeddedServer::spawn` / `NetClient::connect`).
- **Quit inmediato**: `MainMenuAction::Quit => should_quit = true` (main.rs:673), sin
  confirmacion.
- **Lobby Leave inmediato**: el boton `Leave` (screens.rs:1884-1886) devuelve
  `LobbyAction::LeaveLobby` y sale sin confirmar. En lobby no hay partida en curso, pero si
  sos host con invitados, salir disuelve la sala para todos; si estas en una partida
  empezando (`countdown_secs`), es equivalente a abandonar.
- **Reset Defaults inmediato**: `RESET DEFAULTS` (screens.rs:1808-1814) restablece
  `keys` y `cast_modes` sin confirmacion y sin undo; y solo esta en Controls, aunque el
  nombre sugiera todo.
- **Puerto**: `state.host_port_str.trim().parse::<u16>().unwrap_or(DEFAULT_PORT)`
  (screens.rs:1124). Si el jugador escribe "7778abc", "0", "99999" o vacio, BOBA usa 7778
  en silencio. No hay validacion en vivo ni mensaje de error.
- **IP directa**: `parse_host_port(&target)` (main.rs:301-306) usa `unwrap_or(DEFAULT_PORT)`
  para el puerto; revisar que acepte IPv4/hostname con `:puerto`, espacios, y que muestre
  un error claro si la direccion esta vacia o es invalida. El campo `DirectAddr` tiene
  limite de longitud y `digits_only` solo para puerto; la IP no se valida antes de
  intentar conectar.
- **Mensajes de error**: `status_error` se dibuja como una sola linea centrada en 14 px
  (Home, screens.rs:785-792), 13.5 px (Browser 978, Host 1104). No hay wrap; un error con
  la IP ("Could not reach 192.168.100.250:7778") puede entrar justo, pero un mensaje en ES
  mas largo o un error del servidor puede desbordar el panel.
- **Conexion fallida**: el flujo vuelve a Home con `status_error` (main.rs:727-728): el
  jugador pierde lo que estaba haciendo (por ejemplo, escribir la IP) y no tiene un boton
  "Reintentar" junto al error.
- **Ajustes**: `settings.save()` ignora errores (`let _ = fs::write(...)`, settings.rs:558).
  Si el archivo es de solo lectura o el CWD no es escribible, los cambios se pierden al
  cerrar sin aviso. `config_path` es relativo (`boba_settings.cfg`, settings.rs:427-429):
  lanzar BOBA desde otro directorio crea/lee otro archivo y "pierde" los ajustes.
- **Cambios sin guardar**: `SAVE & CLOSE` y los cambios inmediatos conviven: muchos
  controles guardan al vuelo (`should_save = true` -> `settings.save()`) y otros se aplican
  al cerrar; el jugador no sabe cuales ya se guardaron. Esc cierra y guarda? En `main.rs`
  el cierre por Esc dispara `SettingsAction::Closed`, que llama `audio.apply_settings` y
  `settings_ui.reset_transient()` pero **no** llama `settings.save()` (el modal solo guarda
  en `SAVE & CLOSE` o cuando `should_save` ya se disparo al cambiar). Revisar: si un cambio
  pendiente no disparo `should_save`, Esc podria descartarlo.

**Aplicacion a BOBA**:
- **Quit**: confirmacion simple ("Salir de BOBA" / "Cancelar"), con foco inicial en
  Cancelar; Enter en Cancelar no cierra.
- **Leave lobby**: si `is_host` y hay mas de 1 slot humano, o si la partida esta por
  empezar, confirmar ("Salir de la sala" / "Cancelar") explicando que se cierra para todos.
  Para invitado en lobby sin partida, salir directo esta bien (reversible, bajo costo).
- **Reset**: un solo boton por pestana ("Restablecer esta pestana") y uno global
  ("Restablecer todos los ajustes"), ambos con confirmacion; el global incluye UI, audio,
  graficos y controles. Despues de resetear, mantener el modal abierto y mostrar "Valores
  por defecto restaurados".
- **Validacion de puerto**: input solo digitos (o filtrar al escribir), rango 1-65535,
  mensaje inline debajo del campo ("Usa un puerto entre 1 y 65535") y deshabilitar
  `Create Lobby` mientras sea invalido. No fallback silencioso.
- **Validacion de IP**: aceptar `host`, `host:puerto`, IPv4:puerto; error inline debajo del
  campo; conservar el valor al volver de un fallo de conexion; agregar "Reintentar" al
  lado del error.
- **Errores con wrap**: helper `draw_error_line(fonts, loc, text, max_w, x, y)` que mida
  con `measure_medium` y parta en lineas (max 2-3), con icono y color `255,112,98`; ubicar
  debajo del formulario/boton relevante. En Home, si el error viene de conexion, mostrar
  tambien la direccion y boton "Reintentar".
- **Persistencia**: mover `boba_settings.cfg` a un directorio estable (por ejemplo, junto al
  ejecutable o en el directorio de configuracion del usuario segun plataforma; si se
  mantiene CWD, documentarlo) y mostrar error si `fs::write` falla. Como minimo, hacer que
  `save()` devuelva `Result` y que el modal muestre "No se pudo guardar: ...".
- **Guardado explicito vs inmediato**: simplificar a una sola politica. Recomendado para
  immediate mode: cambios en vivo (como ahora) + "Guardado" como micro-feedback + "Cerrar"
  en vez de "SAVE & CLOSE" (o mantener el boton pero que siempre guarde todo al cerrar,
  incluido Esc). Si se mantiene Esc, debe guardar o preguntar.

**Prioridad**: Alta (validacion de puerto, errores con wrap y politica de guardado:
esfuerzo bajo/medio).

---

## 6. Estados de carga, vacios y errores de red

**Que hacen los grandes**: tratan cada estado no-feliz como parte del flujo: cargando,
vacio, error, exito, sin conexion. Nielsen (1993) pide feedback dentro de 1 s y progreso
despues de 10 s; XAG 115 y las guias de error de NN/g piden que el error sea accionable.
Krug recuerda que el usuario no lee, escanea: los estados deben ser obvios sin explicacion.

**Evidencia en BOBA**:
- **LAN scanning**: `browser_scanning` se dibuja siempre en verde (screens.rs:815-822),
  sin distinguir "buscando", "encontré N servidores" o "no encontre nada". No hay spinner
  ni hora del ultimo escaneo. `lan_servers` se llena desde el hilo de discovery; mientras
  tanto la lista vacia muestra `browser_no_servers` (screens.rs:852-858), un texto que ya
  sugiere hostear o usar IP directa pero no ofrece botones para hacerlo.
- **Lista**: `take(5)` fijo (screens.rs:861). El layout reserva 244 px para la lista; 5
  filas de 46 px caben, pero no hay scroll.
- **Conexion**: `draw_lobby_screen` recibe `connecting_to: Option<&str>` y pinta en el
  header `Connecting to {addr}...` (screens.rs:1867-1868). No hay timeout visible,
  spinner, boton Cancelar en el header, ni mensaje de "sin respuesta". El error de
  conexion aparece como `status_error` en Home.
- **Empty lobby**: slots vacios con `lobby_empty_slot` en `112,106,98` (screens.rs:2042),
  contraste 3.46:1 sobre `STONE_INNER` (insuficiente para texto informativo; ver docs 09/11).
- **Outcome**: no tiene estado de error; si el host se cae, no hay aviso de "el host cerro
  la sala" en el outcome ni en lobby (el cliente tiene `err_connection_lost`,
  main.rs:1380, pero no esta claro donde se muestra cuando ya estas en partida).
- **Ajustes / boba_settings.cfg**: si `load()` encuentra un archivo corrupto, ignora valores
  invalidos y sigue con defaults (settings.rs:431+); no avisa al jugador.

**Aplicacion a BOBA**:
- **Browser con ciclo de estado**: `Scanning` (spinner + "Buscando salas en tu red..."),
  `Done(n)` ("N salas encontradas" o "Sin salas LAN"), `Error` ("No se pudo abrir el puerto
  de descubrimiento: ..."). Boton `SCAN LAN`/`Actualizar` siempre visible, con hora de
  ultima busqueda; el estado vacio convierte su sugerencia actual en acciones: "Hostear una
  sala" (vuelve a Home > Host) y "Unirse por IP" (foco al campo de IP).
- **Spinner barato**: 8 segmentos rotando con `GetTime()` (sin allocs, sin assets) o
  simplemente un sufijo animado en el texto; respetar `--screenshot` (sin animacion).
- **Conexion con cancelacion**: header de lobby mostra `Conectando con {addr}...` con
  tiempo transcurrido; boton `Cancelar` claro; a los 5-10 s (configurable) ofrecer
  "Reintentar" / "Volver". Si el servidor rechaza, mostrar el motivo real y conservar la
  direccion en el campo de IP directa.
- **Lista con scroll**: si `lan_servers.len() > 5`, dibujar indicador de scroll (flechas o
  barra) y mover la ventana con rueda/flechas; o paginar con botones `<` `>`. Mantener la
  fila seleccionada visible.
- **Mensaje de desconexion**: en partida/lobby, si se pierde conexion, mostrar un modal
  claro ("Se perdio la conexion con el servidor") con "Volver al menu" y "Reintentar" si
  aplica, en vez de solo un `status_error` que puede quedar tapado.
- **Ajustes**: si `boba_settings.cfg` tiene lineas invalidas, guardar un backup o mostrar
  un aviso suave ("Algunos ajustes no se pudieron leer; se usaron valores por defecto") una
  vez, no en cada frame.

**Prioridad**: Media/Alta (browser scroll y conexion cancelable: medio; spinner/estado:
bajo).

---

## 7. La pantalla de ajustes como flujo

**Que hacen los grandes**: usan defaults sensatos, agrupan por tarea, muestran el efecto
en vivo, permiten deshacer/restablecer y no obligan a reiniciar. XAG 113 aplica a sliders
(tienen que poder manejarse con teclado), y GAG pide opciones de texto/contraste/volumen
separadas. *The Division* y *Hearthstone* muestran que un menu de opciones tambien puede
tener caracter sin volverse un laberinto.

**Evidencia en BOBA**:
- 5 pestanas (Graphics/UI/Audio/Controls/Gameplay) en un modal de 604x586 (escala con
  `s = ui_scale.min((sh-24)/600).max(0.72)`). Tabs a la izquierda o arriba (ver `draw_settings_modal`);
  `SettingsTab` controla el contenido. El modal se cierra con Esc (en Home/InGame) o con
  `SAVE & CLOSE`; `RESET DEFAULTS` solo existe en Controls; en Audio hay botones de prueba
  (`TestMumble`, `TestSfx`) que aplican settings y reproducen preview; en Controls hay 12
  keybinds en 2 columnas y 4 botones de cast mode por slot.
- **UI scale**: slider de 75 a 160% en pasos de 5, muestra `pct% (efectivo%)`; cambia el
  tamano de todo el HUD/menus. En 720p con 75% el HUD puede quedar ilegible (ver doc 09).
- **Volumen**: 4 sliders (master, SFX, UI ping, mumble) 0-100%. Bien que esten separados.
- **Pestana Graphics**: FPS limit (30-300 con checkpoints), vsync, borderless, sombras,
  ambiente animado, eco en foco perdido. Cambios de ventana (vsync/borderless) pueden
  necesitar aplicarse fuera del modal; revisar que se apliquen al instante.
- **Pestana Gameplay**: idioma, cast mode global, attack-move en cursor, TCO toggle/hold,
  right-click minimap, etc. `"Toggle"`/`"Hold"` hardcodeados en pantalla
  (screens.rs:1578).
- **Keybinds**: `settings.keys.set` borra silenciosamente el binding duplicado
  (settings.rs:246-254); el boton de captura dice "Presiona una tecla..."; Esc cancela;
  Backspace/Delete deja sin tecla. No hay deteccion de conflictos visible ni aviso.
- **Foco/teclado**: nada de la pantalla de ajustes es navegable con teclado salvo la
  captura de keybind y los campos de texto de afuera; sliders solo mouse.
- **Guardado**: cambios inmediatos por `should_save` y `SAVE & CLOSE`; errores de escritura
  ignorados; `config_path` relativo; reset parcial.

**Aplicacion a BOBA**:
- **Estructura**: mantener 5 pestanas, pero agregar "Accesibilidad" como pestana propia o
  subseccion dentro de UI (alto contraste, daltonismo, tamano de texto, reducir flashes,
  subtitulos), y mover "Idioma" a UI o una pestana "General" (hoy esta en Gameplay, poco
  descubrible).
- **Reset por alcance**: pie con "Restablecer pestana" (solo los controles de la pestana
  activa) y "Restablecer todo" (todos los ajustes, incluidos volumen, UI scale, graficos),
  ambos con confirmacion y feedback; `RESET DEFAULTS` deja de estar solo en Controls.
- **Keybind conflicts**: al asignar una tecla ya usada, mostrar un aviso no bloqueante
  ("Esa tecla estaba en [accion]; se desasigno") durante 3 s; opcionalmente permitir
  intercambiar (swap) en vez de borrar. No dejar acciones sin tecla sin avisar.
- **Sliders con teclado**: foco + flechas +/-5, Home/End; el valor actual siempre visible;
  para UI scale mostrar siempre el valor efectivo y advertir si queda por debajo del piso
  legible en la resolucion actual.
- **Aplicacion en vivo con preview**: los cambios visuales (UI scale, minimapa, cursor,
  idioma) se aplican al instante (ya se hace al cambiar settings en main.rs); para audio,
  los botones de prueba ya existen, mantenerlos y sumar un "test" de UI click.
- **Feedback de guardado**: reemplazar `SAVE & CLOSE` por `CERRAR` (o mantener texto pero
  con tilde "Guardado" que aparece 1.5 s al pie); si falla el archivo, banner de error
  persistente con la ruta. `Esc` debe tener la misma politica que el boton (guardar y
  cerrar, o preguntar si hay cambios sin guardar si se opta por no autosave).
- **Limites**: validar pares incoherentes (por ejemplo, vsync + FPS cap: se permite, pero
  explicar en una linea; `lock_mouse` solo aplica en partida, indicar "solo en partida").
- **Navegacion**: pestanas con Left/Right (o Q/E) y contenido con Tab/flechas; el modal
  atrapa el foco y Esc cierra; al reabrir, recordar ultima pestana (ya hay `ui_state.tab`).

**Prioridad**: Alta (reset con alcance, keybinds y teclado; esfuerzo medio).

---

## 8. Sonido, microinteracciones y transiciones de menu

**Que hacen los grandes**: el sonido de UI es parte de la experiencia, no un adorno:
confirma acciones, comunica error y da caracter (Jonathan Bell, GDC 2025). Las
microinteracciones bien hechas (Kendrick, NN/g 2018) comunican estado y hacen la interfaz
sentirse viva sin distraer. *Hearthstone* es un ejemplo de UI con personalidad; *Clarity vs.
Style* de Sakurai recuerda que el estilo no puede pelear con la claridad.

**Evidencia en BOBA**:
- Existe `audio.play_ui(SfxId::UiClick / UiConfirm / UiCancel)` y `play_ui` se usa al
  cerrar ajustes (menu e ingame), en acciones de lobby (`SwitchTeam`, `ToggleReady`, etc.),
  al inicio de partida (`MatchStart`) y en la confirmacion de salida (cancel/confirm,
  main.rs:2435-2437). El resto de botones (Home, Browser, Host, tabs de ajustes, toggles,
  sliders) no suenan.
- No hay sonido de hover ni de error; no hay microinteraccion de pressed.
- No hay transiciones entre pantallas: el cambio es instantaneo; el fondo del menu tiene
  overlay oscuro; no hay fade in/out.
- El slider refleja el valor en vivo (`pct_slider_value`) y la perilla crece al arrastrar
  (ui.rs... en `draw_pct_slider`: radio 6.8 -> 8.0), buena microinteraccion existente.
- Las tarjetas de campeon cambian fondo/borde con hover; seleccion con borde `GOLD_TEXT`.
  Bien.
- El tema visual (piedra/bronce/pergamino) da coherencia; los textos de botones en
  mayusculas y el dorado de foco/primario funcionan.

**Aplicacion a BOBA**:
- **Mapa de sonidos**: `UiHover` (muy suave, opcional, solo en botones primarios y a
  volumen bajo, con cooldown por elemento), `UiClick` (click en cualquier boton/tab/toggle),
  `UiConfirm` (acciones positivas: Ready, Create, Save), `UiCancel` (Back, Esc, Cancel),
  `UiError` (error de validacion o conexion), `UiOpen`/`UiClose` (abrir/cerrar modal y
  pestanas). Reusar los `SfxId` existentes o agregar 1-2 sintetizados en `audio.rs`
  (menos de 100 lineas, sin assets). Respetar volumen `ui_ping_vol`/master y `--mute`.
- **Microinteracciones**: `Pressed` (offset/borde), feedback de "Guardado" (tilde que
  aparece y se desvanece), contador de caracteres en campos con limite (nombre 18, IP),
  spinner en scanning, pulso suave al aparecer un error, animacion corta (100-150 ms) de
  apertura de modal/pestana si el presupuesto de render lo permite; siempre con opcion de
  reducir movimiento en accesibilidad.
- **Transiciones**: un fade de 120-180 ms entre `AppScreen` y al abrir modales suaviza los
  cortes sin agregar dependencias; implementable con `DrawRectangle` con alfa decreciente
  usando `GetTime()`/dt, sin tocar la simulacion. En `--screenshot` debe dibujar el estado
  final (sin fade) para capturas deterministas.
- **No saturar**: un solo sonido por accion, sin cola de sonidos; los botones de host
  deshabilitados no suenan.

**Prioridad**: Media (sonidos clave y pressed: bajo; transiciones: bajo/medio).

---

## 9. Lobby online y flujo de partida

**Que hacen los grandes**: el lobby es una sala de espera, no un formulario. Tiene que
comunicar en un vistazo: quienes estan, que campeon eligio cada uno, quien esta listo, que
reglas aplican y que falta para empezar (LoL client y la charla de Laura DeYoung, GDC 2017,
van en esa direccion: una identidad consistente y un espacio flexible para el contenido).
El servidor de BOBA ya aplica reglas de host y estado de slots; la UI tiene que reflejarlas
sin ambiguedad.

**Evidencia en BOBA**:
- Header: nombre del servidor (fallback `"BOBA 3v3 ARAM"` hardcodeado) + `UDP :puerto` +
  `Ping: X ms`; en connecting, `Connecting to {addr}...`; cuando hay countdown,
  `Starting in {:.1}s` centrado en verde 24 px.
- Columnas Blue/Red de 3 slots: nombre, tags `(Host)`/`(You)`, campeon, estado
  (`Bot`/`Ready`/`Picking`) con color; slot vacio en texto gris bajo (`112,106,98`).
- Tarjeta de info del campeon propio (nombre, titulo, pasiva, nombres de Q/W/E/R).
- Barra inferior: 10 cartas de campeon (nombre + tag de kit), `Switch Team`, `Fill bots`,
  `Allow champion swap`, `Allow team swap` (solo host), `Ready` (o `Cancel Ready`).
- `Leave` arriba a la derecha, inmediato.
- El host es quien creo el servidor (`is_host` / `host_slot_id`); los botones de host usan
  `host_clicked` pero se dibujan iguales para todos.
- El lobby no tiene boton de Ajustes; el jugador no puede cambiar volumen/UI sin salir.
- La tarjeta de campeon y las cartas usan `s = ui_scale.clamp(0.85, 1.85)`, bien; pero
  `card_w = ((bar_w - 28 - 8*9) / 10).max(70)`: con 10 cartas en 1280 px, `bar_w` ~1244,
  `(1244-28-72)/10 = 114` px; a UI scale 1.5, `bar_w`=sc(1244) no cabe en 1280 (se sale?
  `bar_w = sw - sc(36)` siempre = 1280 - 54 = 1226; `card_w = (1226 - 42 - 12*9)/10 = 107`,
  pero `gap = sc(8) = 12`; suma 10*107 + 9*12 + 28 = 1206 <= 1226, ok). A UI scale alto
  las cartas se achican porque `bar_w` no crece con `s`; los textos de las cartas usan
  `(16*s).min(card_w*0.22)` y `(12*s).min(card_w*0.16)`: a s=1.85, card_w~107, nsz=23.5,
  tsz=17.1, bien; a s=0.85, card_w=(~1300-...)/10 ~118? en 1280 con s=0.85: gap 7, card_w
  = (1226-28-...)/10; ok.
- `Ready` cambia a `Cancel Ready` y de color; el host no tiene un boton "Start" explicito:
  el inicio es por countdown cuando todos estan listos (o bots llenan), hay que verificar
  que el host entienda que pasa cuando todos estan ready.
- Surrender y pausa en partida: `draw_pause_menu` muestra `Resume`, `Settings`,
  `Change Champion` (si swap permitido), `Switch Team` (si permitido), `Surrender` (si
  aplica) y `Main Menu`; `draw_surrender_panel` arriba al centro con votos y timer;
  `draw_leave_confirm` para salir. `Outcome` tiene Return to Main Menu click-only.

**Aplicacion a BOBA**:
- **Header**: localizar `"Ping"`, `"UDP"`, `"ms"` y el fallback del nombre; mostrar un
  icono de conexion (barras) ademas del numero; en connecting, spinner y boton `Cancelar`
  en el header, no solo `Leave`.
- **Slots**: subir el contraste del slot vacio a >= 4.5:1 (por ejemplo `154,146,128`),
  agregar un icono "+" o "Libre" para que se lea como accion (si aplica) y no como texto
  muerto. Para el host, indicar que puede esperar bots o invitar; para invitados, "Esperando
  jugadores...".
- **Controles de host**: deshabilitar/ocultar con candado para invitados (ver seccion 3);
  para el host, usar toggles claros con etiqueta de estado.
- **Start / countdown**: si el inicio es automatico al estar todos ready, mostrar al host
  una linea "Todos listos: empieza en X s" y permitir `Cancel Ready` hasta el final; si el
  host puede iniciar con bots, agregar boton `Iniciar` primario cuando corresponda.
- **Ajustes en lobby**: agregar boton de engranaje en el header que abra el mismo modal
  (`settings_open` en Lobby) sin salir.
- **Leave**: confirmacion si sos host y hay invitados o countdown activo; texto especifico
  ("Cerrar la sala y volver al menu"); para invitado, salir directo.
- **Pausa**: ordenar acciones por frecuencia/seguridad: Resume arriba, Settings, luego
  acciones de partida y por ultimo Main Menu (peligro). Añadir teclas visibles (Esc/Enter)
  y foco inicial en Resume. En pausa, mostrar tambien un mini resumen de controles (Q/W/E/R,
  TAB scoreboard).
- **Surrender**: el panel tapa el banner superior? Esta en `py = sc(58)` con ancho 380;
  verificar que no se superponga con el banner de partida (que esta en `by = sc(8)`,
  alto 34*s; con s>1 se tocan). Mover el panel debajo del banner o integrarlo; hacer el
  voto accesible por teclado (Y/N) y mostrar quien falta votar.
- **Outcome**: Enter/Espacio vuelven al menu; Esc igual; boton con foco inicial; mostrar
  duracion y K/D/A si estan disponibles; opcion "Jugar de nuevo" (sandbox/local) si es
  barato.
- **Desconexion**: modal claro con "Volver al menu" y "Reintentar" (lobby/partida).

**Prioridad**: Alta (controles de host, contraste de slot y ajustes en lobby: bajo/medio);
Media (outcome con Enter, desconexion: bajo).

---

## 10. Checklist de menus y flujos para BOBA

- [ ] Toda pantalla tiene salida con Esc y boton visible; Esc nunca deja al jugador atrapado.
- [ ] `Home`, `Browser` y `HostSetup` tienen estados claros: normal, cargando, vacio, error.
- [ ] La accion primaria de cada pantalla es unica y evidente; las demas son secundarias.
- [ ] Los botones tienen estados normal/hover/pressed/focus/disabled consistentes.
- [ ] Los controles de host en Lobby se ven deshabilitados (o no se muestran) para invitados.
- [ ] Toda la UI es navegable con teclado (flechas/Tab/Enter/Espacio/Esc) con foco visible.
- [ ] Los sliders se manejan con flechas cuando tienen foco; los keybinds avisan conflictos.
- [ ] Confirmaciones solo para acciones costosas/irreversibles, con etiquetas especificas.
- [ ] Errores de validacion aparecen junto al campo, con wrap y solucion; no hay fallback
      silencioso de puerto/IP.
- [ ] `boba_settings.cfg` se guarda en una ruta estable; el fallo de guardado se informa.
- [ ] Reset de ajustes tiene alcance claro y confirmacion; no resetea solo una parte.
- [ ] La lista LAN muestra todos los servidores (scroll/paginacion) y el escaneo tiene estado.
- [ ] La conexion se puede cancelar y muestra progreso/tiempo; al fallar conserva la IP.
- [ ] El lobby tiene acceso a Ajustes y explica por que espera.
- [ ] El outcome se puede cerrar con Enter/Esc ademas del boton.
- [ ] Hay sonido/feedback en click, confirmar, cancelar, error y guardado (sin saturar).
- [ ] Todos los textos visibles salen de `Locale` (nada de `NEXT`, `Toggle`, `Hold`, `Ping`,
      `UDP`, `FPS`, `K/D`, `SMART/IND/CLICK` sueltos).

---

## Fuentes

- Alita Kendrick, *10 Usability Heuristics Applied to Video Games* (NN/g, 2019-05-19):
  <https://www.nngroup.com/articles/usability-heuristics-applied-video-games/>
- Jakob Nielsen, *Progressive Disclosure* (NN/g, 2006-12-03):
  <https://www.nngroup.com/articles/progressive-disclosure/>
- Jakob Nielsen, *The Power of Defaults* (NN/g, 2005-09-25):
  <https://www.nngroup.com/articles/the-power-of-defaults/>
- Jakob Nielsen, *Confirmation Dialogs Can Prevent User Errors - If Not Overused* (NN/g,
  2018-02-18): <https://www.nngroup.com/articles/confirmation-dialog/>
- Tim Neusesser y Evan Sunwall, *Error-Message Guidelines* (NN/g, 2023-05-14):
  <https://www.nngroup.com/articles/error-message-guidelines/>
- Alita Kendrick, *Microinteractions in User Experience* (NN/g, 2018-10-21):
  <https://www.nngroup.com/articles/microinteractions/>
- Steve Krug, *Don't Make Me Think, Revisited* (3a ed., 2014): <https://sensible.com/dont-make-me-think/>
- Xbox Accessibility Guidelines, XAG 112 UI navigation:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-112-ui-navigation>
- Xbox Accessibility Guidelines, XAG 113 UI focus handling:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-113-ui-focus-handling>
- Xbox Accessibility Guidelines, XAG 115 Error messages:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-115-error-messages>
- Xbox Accessibility Guidelines, XAG 116 Time limits:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-116-time-limits>
- Game Accessibility Guidelines, lista completa: <https://gameaccessibilityguidelines.com/full-list/>
- W3C, *WCAG 2.2 Quick Reference* (1.4.4, 2.1.1, 2.4.7, 2.4.11, 2.5.8):
  <https://www.w3.org/WAI/WCAG22/quickref/>
- Derek Sakamoto, *Hearthstone: How to Create an Immersive User Interface* (GDC 2015):
  <https://youtu.be/axkPXCNjOh8>
- Christian Savoie, *Lessons Learned Creating UI for The Division* (GDC 2017):
  <https://youtu.be/H1MLtML0np0>
- Laura DeYoung, *League of Legends Client Update* (GDC 2017): <https://youtu.be/GB5GO9C5z4U>
- Natalia Rebrova, *Building a Unified Cross-Project UI Framework* (GDC 2019):
  <https://youtu.be/VSYExV7Uz-k>
- Anisa Sanusi, *Dark Patterns: How Good UX Can Be Bad UX* (GDC 2017):
  <https://youtu.be/BYzwoqezAjU>
- Ben Lewis-Evans, *To Err is to Play: Human Error and Game Design* (GDC 2018):
  <https://youtu.be/JyuR2fKvQ20>
- Jonathan Bell, *What Was That Noise: Mastering Creative UI Sound Design with Intention*
  (GDC 2025): <https://youtu.be/13jP9am-MK8>
- Masahiro Sakurai, *Clarity vs. Style* (2022-09-27): <https://youtu.be/UjW_TTNtXEM>
- Masahiro Sakurai, *Menus Define Your World* (2023-05-27): <https://youtu.be/pivfg2DrFfY>
- Referencias cruzadas: [`08-principios-ui-ux-para-juegos.md`](08-principios-ui-ux-para-juegos.md),
  [`09-hud-legibilidad-en-combate.md`](09-hud-legibilidad-en-combate.md),
  [`11-onboarding-accesibilidad-localizacion.md`](11-onboarding-accesibilidad-localizacion.md),
  [`12-auditoria-ui-boba.md`](12-auditoria-ui-boba.md).
- Codigo BOBA citado (al 2026-12-29): `crates/boba-client/src/screens.rs`, `main.rs`,
  `settings.rs`, `i18n/mod.rs`.
