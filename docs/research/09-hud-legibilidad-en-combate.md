# 09 - HUD y legibilidad en combate

En BOBA la pelea dura segundos, hay 6 campeones (10 en 5v5), dos reliquias, oleadas, torretas
y una sola linea. El HUD no es decoracion: es el canal por donde el jugador entiende que
esta pasando y que puede hacer. Este documento baja los principios del doc 08 a decisiones
concretas sobre `crates/boba-client/src/ui.rs`, `minimap.rs`, `screens.rs` y el protocolo.

La regla madre: **primero la pelea, despues el HUD**. Todo lo que se dibuje debe justificar
que compite con la lectura de la accion.

---

## 1. Que entra en el HUD y en que orden

**Que hacen los grandes**: separan la informacion en capas de lectura (Zach Gage, Three
Reads; ver doc 08) y aceptan que el HUD de combate solo muestra lo que cambia una decision
inmediata. Game Maker's Toolkit ("The Power of Video Game HUDs", 2021) muestra que el HUD
puede cambiar como se juega, se siente y se ve un juego; no es un panel de datos. Dead Space
y la charla de Dino Ignacio (GDC 2013) son el ejemplo de HUD diegetico que pertenece al
mundo, mientras Extra Credits ("Diegetic UI - Realistic, or Distracting?", 2019) advierte
que la immersion no puede volverse confusion: si el jugador no entiende el estado, la UI
"tematica" fracasa. Hearthstone (Derek Sakamoto, GDC 2015) y *Clarity vs. Style* de Sakurai
apuntan a lo mismo: claridad y estilo se negocian, no se elige uno.

**Estado actual de BOBA (`ui.rs`)**:
- **HUD inferior** (`draw_combat_hud`, ui.rs:352): panel de 688 px de ancho como maximo
  (`panel_w = sc(688.0).min(sw - 16)`, ui.rs:433) con retrato 3D, nombre, titulo, tres
  lineas de stats, pasiva `P`, cuatro slots `Q/W/E/R`, barra de casteo, vida/escudo/mana y
  tooltip de pergamino al hover. Se recoloca segun `bottom_reserved` para no tapar el
  minimapa.
- **Barras sobre unidades** (`draw_unit_healthbar`, ui.rs:124): subditos 44 px, estructuras
  116 px con 3 pips de calor, campeones 94 px (jugador) u 82 px (otros), con escudo, dano
  remanente y mana.
- **Esquina superior derecha**: FPS, ping (o ms de frame en local), K/D y `TAB: Scoreboard`
  o `AI (F2) ON/OFF` (ui.rs:379-397).
- **Banner superior centro**: reloj, kills azul/rojo (`draw_top_match_banner`,
  screens.rs:2047).
- **Retratos de equipo** (`draw_team_portraits`, ui.rs:950): tarjetas 182x42 px con
  nombre, barras de vida/mana, gema de ulti y cuenta regresiva de respawn.
- **Target frame** (`draw_target_frame`, ui.rs:1055) arriba a la izquierda al seleccionar
  una unidad visible.
- **Death recap** (`draw_death_recap_drawer`, ui.rs:1129), **rueda de ping**
  (`draw_ping_wheel`, ui.rs:1333), **cursor custom** (`CursorKind`, ui.rs:1399+).

**Problema de jerarquia hoy**: compiten demasiados elementos de nivel 2-3 en el mismo
plano visual: FPS/ping y K/D en la esquina (informacion de sistema/de sesion, no de
combate), el banner de kills arriba, la pasiva y stats dentro del panel, los estados
(`hud_attack_move`, `hud_tco_active`, `hud_in_bush`), el titulo del campeon, etc. En una
pelea, el jugador deberia leer en este orden:

1. **Vida/escudo/mana propios y cooldowns Q/W/E/R** (dentro del panel).
2. **Quien esta muerto, quien castea y que skillshot viene** (mundo + barras).
3. **Estado especial** (CC, arbusto, ataque-move, torreta reforzada, calor).
4. **Contexto** (stats, pasiva, timers, K/D, FPS/ping).

**Aplicacion a BOBA**:
- Reordenar visualmente sin agregar widgets: los stats (`AD/AP/ARM/MR/AS/MS`, ui.rs:507-512)
  pasan a una segunda linea colapsable o tooltip; el estado de ataque-move/arbusto/TCO
  sube de 12 px a 13-14 px con icono; el titulo del campeon puede compartir linea con el
  nombre o desaparecer si el retrato ya lo identifica.
- FPS/ping y K/D no son informacion de combate: considerar moverlos a la pausa/scoreboard o
  reducir su peso (14 px en vez de 16), sobre todo porque `K/D` y `FPS` estan hardcodeados
  en ingles (ver doc 11). Dejar `TAB: Scoreboard` como recordatorio de tecla es util.
- Banner de kills: 244x34 px arriba al centro compite con las barras de campeones y los
  numeros de dano que suben; mantenerlo pero revisar que no tape nada en 5v5 y que el
  reloj no parpadee.
- **No agregar** mas indicadores permanentes en el centro; los anuncios de reliquia/oleada
  van en la banda superior o cerca del minimapa (ver seccion 4).

**Prioridad**: Alta (jerarquia y ruido; esfuerzo bajo/medio).

---

## 2. Tamano, contraste y tipografia

**Que hacen los grandes**: tratan la legibilidad como un requisito medible, no como un
gusto. XAG 101 (Text display) fija tamanos minimos: en PC 1080p, cuerpo >= 18 px (36 px en
4K); en consola 1080p >= 26 px (52 px en 4K); escalado hasta 200%; interlineado ~1.5x;
sans-serif como opcion; evitar mayusculas sostenidas y texto centrado/justificado en
parrafos. XAG 102 (Contrast) y WCAG 2.2 (1.4.3 / 1.4.11) piden 4.5:1 para texto normal,
3:1 para texto grande y 3:1 para controles/iconos. Butterick (*Practical Typography*) y
Wathan/Schoger (*Refactoring UI*) agregan: no usar bordes para todo, agrupar con espacio,
una escala tipografica corta y contraste real en los textos secundarios.

**Medicion real de la paleta de BOBA** (calculada sobre los colores del codigo):

| Color de texto | Hex aprox. | Sobre `STONE_BG` (34,30,26) | Sobre `STONE_INNER` (22,19,16) | Veredicto |
|---|---|---|---|---|
| Body `228,220,204` | `#E4DCCC` | 12.15:1 | 13.58:1 | OK |
| Titulo `188,178,158` (ui.rs:505) | `#BCB29E` | 7.88:1 | 8.81:1 | OK |
| Gold `255,222,96` | `#FFDE60` | 12.51:1 | 13.98:1 | OK |
| Bronce `154,126,78` (bordes) | `#9A7E4E` | 4.31:1 | 4.82:1 | OK para no-texto; no usar como texto chico |
| Faint `112,106,98` (screens.rs:2042, slot vacio) | `#706A62` | **3.10:1** | **3.46:1** | **Falla AA (4.5)** |
| Muted `138,132,124` (ui.rs:662, hechizo no listo) | `#8A847C` | **4.47:1** | 5.00:1 | Limite: falla por 0.03 sobre `STONE_BG` |
| Azul equipo `82,174,255` (banner) | `#52AEFF` | 6.98:1 | 7.81:1 | OK |
| Rojo equipo `208,56,52` (relleno) | `#D03834` | 3.39:1 | 3.79:1 | OK como relleno (3:1), no como texto chico |
| Verde exito `112,236,118` | `#70EC76` | 11.00:1 | 12.29:1 | OK |
| Amarillo `214,182,92` | `#D6B65C` | 8.44:1 | 9.43:1 | OK |
| Error `255,112,98` | `#FF7062` | 6.11:1 | 6.83:1 | OK |
| Ink de pergamino `34,26,18` sobre `PARCHMENT_BG` `218,202,162` | - | 10.58:1 | - | OK |

**Problemas de tamano efectivo**:
- El HUD de combate escala con `eff_s = panel_w / 688`, y `panel_w = sc(688).min(sw - 16)`.
  Con `ui_scale_pct = 75` en 720p (`effective_ui_scale` = 0.75), `panel_w = 516` y
  `eff_s = 0.75`: el titulo de 12 px queda en **9 px**, el nombre en 14.25 px, las teclas
  en 11.6 px. En 1080p con UI 75% (`base = 1.5 * 0.75 = 1.125`) queda mejor, pero el
  jugador puede bajar el HUD a un tamano ilegible.
- `draw_unit_healthbar` limita `s = ui_scale.clamp(0.85, 2.2)` (ui.rs:134); el nombre de
  campeon/estructura usa `fsz = 13.0 * s` (ui.rs:220), minimo ~11 px.
- El modal de ajustes usa `s = ui_scale.min((sh - 24) / 600).max(0.72)` (screens.rs:1161):
  con `s = 0.72`, las notas de 13 px quedan en ~9.4 px.
- Tooltip de pergamino: ancho 312, cuerpo 14 px, wrap manual (`wrap_text`); es legible en
  escritorio pero no crece con XAG 101 (PC 1080p pide 18 px de cuerpo). Si se agrega opcion
  de texto grande, el tooltip deberia escalar con ella.

**Aplicacion a BOBA**:
- **Piso de legibilidad**: ningun texto informativo por debajo de 12 px efectivos, y el
  cuerpo de tooltips/descripciones a 15-16 px como minimo (ideal 18 px en 1080p). Para el
  HUD, en vez de multiplicar todo por `eff_s`, fijar minimos por elemento:
  `fsz = (13.0 * s).max(12.0)`, `title = (12.0 * eff_s).max(12.0)`, `key_lbl >= 13 px`,
  `hp_str >= 14 px`.
- **Limitar el rango de UI scale** o compensar: si el jugador elige 75% para que entre mas
  mundo, el HUD no deberia encogerse por debajo de un piso; o mostrar una advertencia
  ("el HUD puede quedar ilegible a 75% en 720p").
- **Subir los dos grises que fallan**: `112,106,98` -> al menos `154,146,128` (~5.4:1 sobre
  `STONE_BG`) y `138,132,124` -> `168,160,146` (~6.8:1), reservando el gris bajo solo para
  elementos deshabilitados (que igual deben cumplir 3:1 como componente).
- **No depender de mayusculas para jerarquia**: BOBA usa mayusculas en botones y titulos;
  esta bien para botones cortos (exentos en XAG 101), pero no para tooltips ni mensajes de
  error. Preferir sentence case en descripciones y textos largos.
- **Interlineado**: el tooltip y el recap usan lineas de 14-16 px; revisar que el leading
  sea >= 1.35x y que las lineas no superen ~45-70 caracteres en paneles de 312-420 px.
- **No usar bronce como color de texto**: el borde `BRONZE` es 4.31:1 (pasable como
  no-texto), pero si se usa para etiquetas chicas falla 4.5; usar `BRONZE_HI` o `GOLD_TEXT`.

**Prioridad**: Alta (contraste y piso de tamano; esfuerzo bajo).

---

## 3. Color, formas y estados: no depender solo del color

**Que hacen los grandes**: XAG 102 pide que el color nunca sea el unico portador de
significado y sugiere combinar color con forma, texto o icono; XAG 103 (Additional cues)
repite la idea para pistas de juego; GAG (Basic) incluye "no usar solo color para transmitir
informacion". WCAG 2.2 1.4.1 (Use of Color, A) es la misma regla. Ejemplos utiles: los pips
de calor de BOBA ya combinan *cantidad* de segmentos + color (buen patron); las barras de
equipo solo cambian por color.

**Evidencia en BOBA**:
- **Barras de vida**: el color distingue equipo (`Team::Blue` 64,154,238; `Team::Red`
  218,56,48; `Neutral` 218,178,58; jugador 52,208,82; ui.rs:250-262). El contorno
  (`frame_col`) y la posicion espacial ayudan, pero en gris o con daltonismo rojo-verde dos
  campeones enemigos/aliados pueden verse parecidos si no se leen nombres o retratos. Los
  nombres sobre las barras se muestran segun `name_display`, lo que ayuda.
- **Gema de ulti en retratos de equipo** (ui.rs:1015-1030): verde si `ult_cd <= 0.05`,
  gris si no. Es **estado por color unicamente**; no hay forma (llena/vacia, anillo, icono).
- **Estados en panel** (ui.rs:515-519):
  - `hud_attack_move` -> texto rojo `255,112,92` (6.11:1, OK);
  - `hud_tco_active` -> texto dorado `GOLD_TEXT`;
  - `hud_in_bush` -> texto verde `112,236,118`.
  Son cadenas de texto, asi que no dependen solo del color, pero el texto es el mismo tipo
  y tamano (12 px), y el color es lo que mas los diferencia a simple vista. Agregar un
  prefijo/icono (`[!]`, `[OJO]`, `[OCULTO]`) o cambiar a una etiqueta con fondo.
- **Torreta reforzada**: `format!("{} [FORT]", lbl.name)` (ui.rs:216) y marco gris azulado;
  `[FORT]` esta hardcodeado y no existe en el locale; el jugador nuevo no sabe que
  significa (ver doc 11 y seccion 4).
- **Banner superior**: azul y rojo se distinguen por color y por posicion (izquierda/
  derecha); los marcadores dicen `AZUL`/`ROJO` (`hud_blue_short`/`hud_red_short`) en 14 px,
  bien. En el HUD los numeros de kill usan azul claro y rojo claro.
- **Ping wheel** (`draw_ping_wheel`, ui.rs:1333): los 4 pings tienen color y direccion;
  verificar que tambien tengan icono/texto (si dependen de color, agregar simbolo).
- **Cursor custom** (`CursorKind`, ui.rs:1399+): cambia segun contexto (ataque-move,
  target champions only, etc.). Bien que sea forma y no solo color; asegurarse de que el
  cursor de ataque-move se distinga del normal tambien en tamano/forma, no solo tinte.

**Aplicacion a BOBA**:
- **Barras de equipo**: mantener color, sumar una marca sutil de equipo en las barras de
  campeon (por ejemplo, muesca/rombo a la izquierda para azul, a la derecha para rojo) o
  un icono de equipo en el target frame; en opciones, un modo "alto contraste" que cambie
  la paleta de unidades.
- **Gema de ulti**: mostrar la gema llena con borde `GOLD_TEXT` si esta lista y un anillo
  vacio/oscuro con cuenta regresiva si no; agregar numero de segundos (ya existe `cd_s`
  chico debajo); que "listo" se lea tambien por forma.
- **Estados**: convertir `hud_attack_move`, `hud_tco_active`, `hud_in_bush` en chips con
  icono + texto a 13-14 px, en una banda fija sobre la barra de HP; nunca solo color.
- **`[FORT]`**: mover a `Locale` como `hud_fortified_tag` (ES: `[REFORZADA]`), y mostrar
  ademas un icono de escudo junto al nombre de la torreta cuando `reinforced` esta activo,
  con tooltip explicando "Reinforced Armor: 66.6% menos dano sin subditos enemigos cerca".
- **Test de daltonismo**: pasar las capturas de `--screenshot` por un simulador
  deuteranopia/protanopia y revisar que sigan distinguiendose: equipo, vida vs escudo
  (hoy escudo se dibuja como segmento claro a la derecha de la barra: buena pista adicional),
  calor de torreta, gema de ulti y estados.

**Prioridad**: Alta (gema de ulti y estados; esfuerzo bajo/medio).

---

## 4. Timers, anuncios y memoria: que el HUD recuerde por el jugador

**Que hacen los grandes**: LoL 2024 (Split 3) agrego anuncios de objetivos epicos para
"reducir la carga de timers y pings en el chat"; Dota 7.38 puso a Roshan en el minimapa con
estado y timer al respawn, y 7.39/7.40 sumaron iconos/timers pingables para Tormentor. La
idea es siempre la misma: el dato que el jugador necesita para decidir (cuando vuelve la
reliquia, cuando sale la proxima oleada, cuando cae el inhibidor) se muestra en el HUD y en
el minimapa, no se deja librado a la memoria. En BOBA ya existe el equivalente parcial:
- **Reliquias**: el snapshot trae `NetRelic { available, cooldown_ds }` en
  `WorldSnapshot::relics` (boba-protocol), y el minimapa dibuja solo un punto esmeralda
  cuando estan activas (`minimap.rs:255-256`). No hay timer ni anillo de progreso.
- **Oleadas**: `World::wave_timer` y `wave_number` existen en `boba-sim` pero no viajan en
  el snapshot; el cliente no puede mostrar "proxima oleada en X s" sin agregarlos o
  derivarlos de `match_time_secs` + reglas.
- **Inhibidor**: `INHIBITOR_RESPAWN_DURATION = 90 s`; el HUD de estructura no muestra
  cuenta regresiva de respawn.
- **Torreta**: los 3 pips de calor ya comunican `Warming Up` (ui.rs:193-214); el estado
  `Reinforced Armor` solo se ve como `[FORT]` y un marco distinto; el jugador no ve cuando
  se desactiva ni por que.
- **Surrender**: `draw_surrender_panel` (screens.rs:2242) muestra avisos de 4 s y timer;
  los votos ajenos se ven en `SurrenderVoteInfo`. Revisar que el estado "1/3 votos" y el
  tiempo restante sean legibles y no solo por color.
- **Respawn**: la cuenta regresiva esta en la pastilla de muerte (`Respawning in {:.1}s`,
  ui.rs:835), en retratos de equipo y en scoreboard. Bien.
- **Objetivos configurados por `MatchRules`** (por ejemplo `DEATHMATCH_3V3` sin oleadas):
  cualquier timer/anuncio debe leer las reglas del modo, no asumir ARAM.

**Aplicacion a BOBA** (respetando el presupuesto de red: snapshot < 1200 bytes, filtrado
por equipo):
- **Reliquia en minimapa**: si `available == false`, dibujar el icono en gris con un anillo
  de progreso usando `cooldown_ds / duracion`; al hover o cerca, mostrar `Reliquia: 23 s`.
  Al estar disponible, pulso suave (sin parpadeo rapido) y sonido/aviso cuando vuelve.
- **Banner de reliquia**: cuando una reliquia se activa o esta por activarse (por ejemplo
  5 s antes), un aviso de una linea en la banda superior: "Reliquia lista en 5 s". Se puede
  derivar del `cooldown_ds` ya presente sin tocar el protocolo.
- **Proxima oleada**: agregar `wave_timer_ds: u8` y `wave_number: u8` al snapshot (2 bytes)
  o derivarlos en cliente; mostrar una barra fina en el minimapa o un pequeno texto bajo el
  reloj. Si se agrega al protocolo, test de tamano de snapshot y de filtro de equipo.
- **Inhibidor**: cuenta regresiva en el minimapa y en la barra de estructura cuando esta
  muerto; al volver, anuncio breve. Reusar `NetStructure`/estructura ya enviada.
- **`[FORT]`**: tooltip con la regla exacta (66.6% de reduccion, requiere subditos
  enemigos en rango) y un indicador de "subditos en rango" si el dato existe; si no, al
  menos explicar la condicion en el tooltip del target frame.
- **Regla de anuncios**: maximo un anuncio de objetivo a la vez, duracion 2.5-3.5 s, sin
  parpadeo, prioridad: inhibidor/nexo > reliquia > oleada > calor de torreta. No tapar el
  centro de la pantalla; ubicar en banda superior bajo el banner o sobre el minimapa.
- **Cross-ref**: doc 05 secciones 2 y 3 ya detallan que timers existen en sim y que falta
  en red; este doc solo fija la presentacion.

**Prioridad**: Alta (reliquia/oleada; valor de claridad alto, esfuerzo bajo en cliente para
reliquia; medio si se toca el protocolo).

---

## 5. Muerte, respawn y recuperacion de informacion

**Que hacen los grandes**: convertir la muerte en una pausa de lectura, no en tiempo
muerto. La pantalla de muerte de LoL (Season 2, 2025) y el death recap buscan que el
jugador entienda que lo mato y que pueda planear el respawn. La Ley de Peak-End sugiere que
los momentos de mayor intensidad (muerte, final de partida) son los que mas se recuerdan.

**Evidencia en BOBA**:
- Al morir: velo + pastilla `Respawning in {:.1}s` (ui.rs:835), retratos de equipo con
  cuenta regresiva, scoreboard con timers. El jugador sigue viendo el mundo.
- `draw_death_recap_drawer` (ui.rs:1129): encabezado `SCROLL OF THE FALLEN (LAST 12s)`
  (locale), duracion del combate, tiempo de CC, barra total AD/AP/True, deconstruccion por
  fuente, y tips (`recap_tip_turret/minions/cc/magic/physical/generic`). El resumen se
  puede colapsar/expandir (`recap_expanded`), con etiqueta `DEATH RECAP [+]` **hardcodeada
  en ingles** (ui.rs:1157) y cabecera `DEATH RECAP (...)` tambien hardcodeada (ui.rs:1194).
- El recap aparece como panel dibujado dentro del HUD de combate; hay que verificar si se
  abre por defecto o solo al hacer click, y si el jugador sabe que existe.
- El tip se elige por causa de muerte; es una buena base de aprendizaje, pero si el
  jugador muere rapido y hace click en "Return" sin leer, el aprendizaje se pierde.

**Aplicacion a BOBA**:
- **Primera muerte de la partida**: abrir el recap automaticamente (o mostrar un hint de
  3 s "Haz click en DEATH RECAP para ver que te mato") para que el jugador descubra la
  funcion; despues dejarlo colapsado. Nunca bloquear el respawn por el panel.
- **Localizar todo**: `DEATH RECAP [+]` y `DEATH RECAP (...)` a `Locale` (`recap_drawer_title`,
  `recap_drawer_header`), con ES/EN.
- **Legibilidad**: cuerpo >= 13 px efectivos, no mas de 2-3 fuentes por fila, y el color
  de AD/AP/True acompanado de etiqueta (ya hay texto `AD`, `AP`, `total`; pasar a locale).
- **Timers de respawn**: en el HUD de muerte mostrar tambien el estado de reliquias y
  oleada (si el jugador esta muerto, es el mejor momento para leer el mapa).
- **Camara**: evaluar (fuera de alcance minimo) camara libre o saltar a aliados mientras
  se espera; si no se implementa, al menos mantener visible el minimapa y los anuncios.
- **Peak-End**: el final de partida (`draw_match_outcome`, screens.rs:2462) tiene titulo
  Victory/Defeat, subtitulo, score y un boton "Return to Main Menu". Añadir Enter/Esc para
  volver y un resumen corto de la partida (duracion, K/D/A si existe) para cerrar bien la
  experiencia.

**Prioridad**: Media (localizacion y descubrimiento del recap: bajo; camara: alto).

---

## 6. Tooltips, target frame y pings

**Que hacen los grandes**: divulgacion progresiva (Nielsen, 2006): la info basica a la
vista y el detalle al hover/foco. Los tooltips no deben ser la unica forma de acceder a
informacion critica, y en juegos con mando/teclado deben abrirse tambien con foco (XAG
113: el foco tiene que ser visible y moverse de forma logica). Fitts aplica a los botones
de la rueda de ping: sectores grandes, separados, con direccion clara.

**Evidencia en BOBA**:
- Tooltip de pergamino (`draw_parchment_tooltip`, ui.rs:875): ancho 312, cuerpo 14 px,
  `wrap_text`, footer `Hold [Shift] for exact numbers` (locale `hud_hold_shift`, ui.rs:767).
  Colores de pergamino con contraste alto (ink 10.58:1, muted 5.96:1). Buen trabajo de
  tema; revisar tamano y que el texto no se corte en ES (los textos en espanol son mas
  largos).
- El tooltip aparece al hover del mouse sobre la pasiva/slots; en teclado no hay forma de
  "hoverear" (no hay foco). Quien juega con teclado o mando no puede leer habilidades.
- Target frame (`draw_target_frame`, ui.rs:1055): muestra retrato, nombre, vida, stats
  (`AD ... AP ... MS ...`, ui.rs:1121), barra de casteo/estado. Ubicado arriba a la
  izquierda; en 1280x720 con UI scale alto puede chocar con el minimapa o los retratos de
  equipo (que se posicionan `minimap_top_y`, ui.rs:966).
- Rueda de ping (`pick_ping_wheel_selection`, ui.rs:1312; `draw_ping_wheel`, ui.rs:1333):
  seleccion por direccion; cuatro pings tacticos con color. Verificar que tenga icono,
  etiqueta y que se pueda abrir/cerrar con tecla (ya existe binding `PingWheel` en
  `BindAction`, settings.rs:152). En teclado, el binding actual funciona? Revisar que la
  rueda se maneje con mouse y teclas de direccion, y que Esc la cancele (main.rs:873-875
  ya la cierra con Esc).
- El `Hold [Shift]` para numeros exactos es un buen patron de divulgacion progresiva, pero
  depende de que el jugador lo lea en el footer; en el HUD, los numeros de vida/mana ya
  son exactos en la barra, bien.

**Aplicacion a BOBA**:
- **Tooltip por foco**: cuando el foco de teclado/mando esta en la pasiva o un slot, abrir
  el mismo tooltip; mostrar un hint de teclas en la parte inferior del panel ("[Shift]
  exactos").
- **Evitar que el tooltip tape la pelea**: anclarlo arriba del panel (o al lado opuesto al
  cursor) y limitar su altura; en combate, el hover accidental sobre slots no deberia
  cubrir skillshots (el HUD ya esta abajo, pero el tooltip sube).
- **Rueda de ping**: sectores >= 60 px de radio, etiqueta textual + icono ademas del
  color, seleccion por mouse y por teclado (flechas/WASD + Enter), cancelar con Esc;
  confirmar el ping con sonido y un eco visual breve. Revisar que `PING` no se dispare
  por error al apuntar con click derecho.
- **Target frame**: mostrar estado `Reinforced`/`Invulnerable` con icono y texto localizado;
  si el objetivo es torreta, mostrar su rango o advertencia solo en sandbox (regla de
  anti-maphack en AGENTS.md: nunca rangos de torreta enemiga en online).
- **Pings y anti-spam**: respetar el limite de 5 pings cada 6 s del servidor; en cliente,
  deshabilitar visualmente el boton de ping durante el cooldown (estado disabled real).

**Prioridad**: Media (foco en tooltips y accesibilidad de ping wheel: medio).

---

## 7. Personalizacion y accesibilidad del HUD

**Que hacen los grandes**: GAG (Basic/Intermediate) pide remapeo de controles, redimensionar
o reorganizar la UI, controles por teclado/mando, tamano de texto y contraste ajustables,
opciones de volumen separadas y no depender de un solo sentido. XAG 112/113/114 cubren
navegacion, foco y contexto de UI; XAG 101/102 cubren texto y contraste. La personalizacion
util es la que resuelve una necesidad concreta (vista, audicion, motricidad), no un menu de
sliders por moda.

**Lo que BOBA ya tiene** (`settings.rs`, `screens.rs`):
- `ui_scale_pct` 75-160 (efectivo 0.75-2.6x), `minimap_scale_pct` 60-200, lado del minimapa
  (`minimap_left`), `name_display` (modo de etiquetas de nombre), `cursor_scale_pct`
  55-160, `lock_mouse`, `minimap_right_click_move`.
- Volumenes separados: master, SFX, UI ping, mumble (4 sliders; `SfxId` aparte).
- Remapeo de 12 acciones (`BindAction::ALL`), reset de controles, modo de casteo por
  hechizo (`SMART/IND/CLICK`), `target_champs_only_toggle`, `show_range`, `stop`,
  `ping_wheel`, `center_camera`, `toggle_camera_lock`.
- Graficos: FPS limit 30-300 con checkpoints 30/60/120/144/240/300, vsync, borderless,
  sombras, ambiente animado, eco en foco perdido.

**Lo que falta o es debil**:
- No hay opcion de **alto contraste** ni de **daltonismo** (paleta de equipos/estados).
- No hay **tamano de texto independiente** del UI scale global (el HUD y los menus escalan
  juntos; subir el texto agranda botones y puede romper layouts).
- No hay **transparencia/opacidad del HUD** ni opcion de ocultar elementos (FPS/ping,
  retratos de equipo, banner) para quien quiere una pantalla mas limpia.
- No hay **subtitulos/captions** para cues de audio (pings, avisos de reliquia, ulti de
  torreta): `AGENTS.md` ya asocia audio a eventos visibles, pero un aviso textual de ping
  ("Rick: Retirarse!") y de reliquia ayudaria a jugadores sordos y a quien juega sin
  sonido.
- No hay **opcion de movimiento reducido / sin flashes**: el `hit_flash` del shader sube a
  0.72 (rig.rs:155/224/563) y el HUD no tiene control sobre intensidad; no se observo
  screen shake en el cliente, pero si flashes de impacto y VFX. XAG 117/118 y WCAG 2.3.1
  (tres flashes) y 2.2.2 (pausa/ocultar movimiento > 5 s) son la referencia. Para BOBA el
  riesgo de fotosensibilidad es bajo (no hay destellos estroboscopicos), pero conviene
  una opcion "reducir flashes" que baje `uHitFlash` y desactive pulsos fuertes.
- No hay **soporte de mando** (no aparece `IsGamepad*` en el cliente): GAG y XAG 107/112
  lo piden para consola, pero en PC es una mejora de alcance medio; al menos teclado en
  menus (ver doc 10).
- El slider de UI scale es solo de arrastre; sin teclado no se puede ajustar con precision.
- `reset defaults` no resetea UI scale, minimapa, volumen ni graficos (ver doc 12).

**Aplicacion a BOBA**:
- **Pestana "Accesibilidad"** (o subseccion en UI/Gameplay) con: alto contraste para texto,
  daltonismo (paleta de equipo), tamano de texto del HUD (independiente del UI scale),
  opacidad/visibilidad de elementos del HUD, reducir flashes, avisos visuales de audio
  (subtitulos cortos), velocidad de casteo/indicadores (si aplica).
- **No romper presupuesto**: todas estas opciones viven en `GameSettings` y solo cambian
  constantes de dibujo; no tocan `boba-sim` ni el protocolo. Persistir en
  `boba_settings.cfg` con claves nuevas y defaults compatibles (`load()` ignora claves
  desconocidas y valores invalidos, settings.rs:431+; agregar tests de parseo).
- **HUD configurable sin romper jerarquia**: permitir ocultar FPS/ping y retratos de equipo,
  pero no permitir ocultar vida/mana/cooldowns del jugador.
- **Subtitulos de eventos**: una linea breve arriba del panel o en la banda de anuncios
  ("Ping: Retirarse", "Reliquia lista", "Torreta reforzada") con texto localizado;
  encender por defecto bajo `--mute`? No: por opcion del jugador.
- **Accesibilidad de entrada**: sliders ajustables con flechas cuando tienen foco; toggles
  con Enter/Espacio; ver doc 10 para foco y navegacion.

**Prioridad**: Media (alto contraste, tamano de texto y reducir flashes: medio; mando: bajo
para el alcance actual).

---

## 8. Checklist de HUD para BOBA

- [ ] En una captura con 6 campeones, en < 1 s se ve quien esta muerto, quien castea y
      donde estan las reliquias.
- [ ] Vida/escudo/mana y cooldowns Q/W/E/R son lo mas contrastado del panel.
- [ ] El HUD no tapa al campeon, al enemigo ni al skillshot en el centro.
- [ ] Ningun texto informativo baja de 12 px efectivos con UI scale 75% en 720p.
- [ ] Textos de cuerpo >= 4.5:1; controles/iconos >= 3:1; ningun texto critico usa
      `112,106,98` ni `138,132,124`.
- [ ] Estados (arbusto, ataque-move, TCO, reforzada, invulnerable) se distinguen sin color.
- [ ] La gema de ulti de los retratos se entiende llena/vacia, no solo verde/gris.
- [ ] Reliquia y proxima oleada tienen timer visible (minimapa o HUD) sin depender de memoria.
- [ ] Los anuncios duran 2.5-3.5 s, uno a la vez, fuera del centro.
- [ ] El death recap es descubrible, se puede leer y esta 100% localizado.
- [ ] Tooltips y rueda de ping se pueden usar con teclado; Esc cancela.
- [ ] FPS/ping, K/D, `[FORT]`, `DEATH RECAP`, `AD/AP/ARM/MR/AS/MS` y `ms` estan en locale.
- [ ] En `--screenshot` y con `--mute` se puede leer toda la info critica sin audio.
- [ ] Las opciones de accesibilidad nuevas no agregan allocs en el hot path ni tocan la sim.

---

## Fuentes

- Zach Gage, *Designing for Subway Legibility* (Three Reads):
  <https://web.archive.org/web/2023/http://stfj.net/DesigningForSubwayLegibility/>
- Game Maker's Toolkit, *The Power of Video Game HUDs* (2021-04-29):
  <https://youtu.be/4Bv45aPMGyI>
- Extra Credits, *Diegetic UI - Realistic, or Distracting?* (2019-08-14):
  <https://youtu.be/-auyB19Mc6U>
- Dino Ignacio, *Crafting Destruction: The Evolution of the Dead Space User Interface*
  (GDC 2013): <https://youtu.be/pXGWJRV1Zoc>
- Derek Sakamoto, *Hearthstone: How to Create an Immersive User Interface* (GDC 2015):
  <https://youtu.be/axkPXCNjOh8>
- Masahiro Sakurai, *Clarity vs. Style* (2022-09-27): <https://youtu.be/UjW_TTNtXEM>
- Masahiro Sakurai, *Menus Define Your World* (2023-05-27): <https://youtu.be/pivfg2DrFfY>
- Xbox Accessibility Guidelines, XAG 101 Text display:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-101-text-display>
- Xbox Accessibility Guidelines, XAG 102 Contrast:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-102-contrast>
- Xbox Accessibility Guidelines, XAG 103 Additional cues:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-103-additional-cues>
- Xbox Accessibility Guidelines, XAG 113 UI focus handling:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-113-ui-focus-handling>
- Xbox Accessibility Guidelines, XAG 117 Motion & distractions:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-117-visual-distractions-motion>
- Xbox Accessibility Guidelines, XAG 118 Photosensitivity:
  <https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-118-photosensitivity>
- Game Accessibility Guidelines, lista completa: <https://gameaccessibilityguidelines.com/full-list/>
- W3C, *WCAG 2.2 Quick Reference* (1.4.1, 1.4.3, 1.4.11, 2.2.2, 2.3.1):
  <https://www.w3.org/WAI/WCAG22/quickref/>
- Matthew Butterick, *Practical Typography*: <https://practicaltypography.com/>
- Adam Wathan y Steve Schoger, *Refactoring UI*: <https://www.refactoringui.com/>
- Riot Games, *2024 Split 3 Gameplay Changes* (2024-09-10):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2024-split-3-gameplay-changes/>
- Valve, notas 7.38 (2025-02-19), 7.39 (2025-05-22) y 7.40 (2025-12-16):
  <https://www.dota2.com/patches/7.38>, <https://www.dota2.com/patches/7.39>,
  <https://www.dota2.com/patches/7.40>
- Riot Games, *Season 2 Gameplay Changes Preview* (2025-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-season-2-gameplay-changes-preview/>
- Referencias cruzadas: [`05-claridad-legibilidad-feedback.md`](05-claridad-legibilidad-feedback.md),
  [`08-principios-ui-ux-para-juegos.md`](08-principios-ui-ux-para-juegos.md),
  [`11-onboarding-accesibilidad-localizacion.md`](11-onboarding-accesibilidad-localizacion.md).
- Codigo BOBA citado (al 2026-12-29): `crates/boba-client/src/ui.rs`,
  `screens.rs`, `minimap.rs`, `settings.rs`, `main.rs`, `rig.rs`, `i18n/en.rs`, `i18n/es.rs`.
