# Investigacion de diseno: LoL y Dota 2 aplicada a BOBA

Base de conocimiento curada en dos partes:

- **Parte I (docs 01-07)**: a partir de dev logs, articulos de diseno y parches oficiales de
  League of Legends y Dota 2, filtrada por relevancia para **BOBA** (ARAM 3v3 en un puente, sin
  oro, items ni niveles, con simulacion determinista a 60 Hz).
- **Parte II (docs 08-12)**: investigacion de UI/UX para juegos (libros, NN/g, leyes de UX,
  Xbox Accessibility Guidelines, WCAG 2.2, GAG, GDC) con auditoria del cliente actual.

El objetivo no es copiar mecanicas de otros juegos, sino entender **por que** los estudios
grandes toman ciertas decisiones y que de eso aplica a un MOBA chico, sin economia y sin mapas
de tres lineas.

La Parte II vive al final de este archivo (seccion 6) y su bibliografia propia en
[`FUENTES-ui.md`](FUENTES-ui.md).

---

## 1. Metodo y alcance

### Que se leyo

- **League of Legends**: articulos de `/dev` del blog oficial (2022-2026): diseno de modos
  (ARAM, ARAM: Mayhem, Arena, Brawl), gameplay previews, Quick Gameplay Thoughts, Champion
  Insights y reworks/midscopes.
- **Dota 2**: notas de parche mayores (7.33, 7.36, 7.38, 7.40, 7.41, 7.42) obtenidas del
  datafeed oficial de parches, mas blog posts de Valve (Turbo Mode, "Learning from the Past",
  "Between the Lanes") via Steam News.

### Que quedo fuera a proposito

- Sistema de oro, items, runas, niveles, Jungla, carriles multiples y matchmaking: BOBA no los
  tiene; solo se tomaron principios generales cuando aportaban (por ejemplo, "el poder debe
  estar en el campeon, no en el item").
- Dev updates en video de LoL y videos de Dota (sin transcripcion).
- Dev blogs antiguos de LoL anteriores a 2022 (la mayoria ya no estan en el sitio actual).
- Dota 2 "dev forum" (hoy vive como issues en GitHub): es ruido de bugs y sugerencias, no
  pensamiento de diseno curado.

### Como se escribe cada ficha

Cada hallazgo sigue la misma estructura:

- **Que hacen los grandes**: la idea de diseno en una o dos frases.
- **Evidencia**: juego, fuente y fecha, con datos concretos cuando los hay.
- **Aplicacion a BOBA**: estado actual en el repo (archivo/constante) y una propuesta concreta.
- **Prioridad**: Alta / Media / Baja segun impacto y costo para BOBA.

Las citas de texto se mantienen cortas y el resto es sintesis propia. Las URLs completas de
cada fuente estan al final de cada documento y recopiladas en [`FUENTES.md`](FUENTES.md).

---

## 2. Indice

| Archivo | Contenido |
|---|---|
| [`01-combate-pacing-y-kits.md`](01-combate-pacing-y-kits.md) | Ritmo de combate, presupuesto de poder, counterplay y lecciones de kits/rework |
| [`02-modos-aram-arena-brawl.md`](02-modos-aram-arena-brawl.md) | Identidad de modo, variantes de ARAM, Arena y Brawl |
| [`03-ritmo-comeback-snowball.md`](03-ritmo-comeback-snowball.md) | Snowball, comeback, resurrecciones, anti-estancamiento y curación |
| [`04-subditos-torretas-objetivos.md`](04-subditos-torretas-objetivos.md) | Oleadas, torretas, placas, backdoor, objetivos y fases de partida |
| [`05-claridad-legibilidad-feedback.md`](05-claridad-legibilidad-feedback.md) | Legibilidad en pelea, tooltips, anuncios, pings y pantalla de muerte |
| [`06-bots-practica-y-onboarding.md`](06-bots-practica-y-onboarding.md) | Bots, sandbox, modes de bajo riesgo y primeros pasos |
| [`07-proceso-iteracion-y-lecciones.md`](07-proceso-iteracion-y-lecciones.md) | Como iteran Riot/Valve, que salio mal y que se revirtio |

---

## 3. Foto actual de BOBA (para leer las propuestas)

Resumen de sistemas relevantes al momento de esta investigacion:

- **Modo principal**: ARAM 3v3 en el puente `AramBridge`, una sola linea con arbustos,
  reliquias de vida y cadena de estructuras `Torreta exterior -> Inhibidor -> 2 Torretas de
  Nexo -> Nexo`.
- **Sin economia**: no hay oro, items, runas ni niveles. Todo el poder viene del kit y de los
  stats base del campeon.
- **Presets**: `MatchRules` en `crates/boba-sim/src/rules.rs` tiene `ARAM_3V3`, `ARAM_5V5`,
  `URF_3V3` (`cooldown_mult = 0.25`) y `DEATHMATCH_3V3` (sin oleadas, primera a 15 kills).
- **Respawn de campeon**: 5 s base; recien a los 180 s empieza a escalar +2 s por minuto hasta
  un tope de 30 s (`rules.rs`, `champion_respawn_duration` en `world/mod.rs`).
- **Estructuras**: el inhibidor reaparece a los 90 s (`INHIBITOR_RESPAWN_DURATION`); las
  torretas no reaparecen; el nexo solo es atacable con el inhibidor y las dos torretas de nexo
  caidas (`world/ai.rs`).
- **Súbditos**: primera oleada a los 4 s, luego cada 22 s (`wave_interval_secs`); cañon cada
  tercera oleada; super súbdito cuando el inhibidor enemigo esta caido; aparicion escalonada
  cada 0.68 s (`world/ai.rs`, `step_minion_spawner`).
- **Reliquias de vida**: dos en el mapa; curan 15% de vida y 15% de maná; 15 s de recarga
  inicial y 45 s despues de usarse (`HealthRelicState` en `world/mod.rs`).
- **Torretas**: rango 10.5 m; `Warming Up` (heat que sube al atacar campeones y decae a los
  5 s), `Reinforced Armor` (66.6% de reduccion de dano si no hay súbditos enemigos en rango),
  balas penetrantes (30% de armadura ignorada) y `Clutch Fizzle` si la torreta muere en vuelo
  (`world/combat.rs`, `world/ai.rs`).
- **IA**: bots de sparring `F2` en sandbox (`step_sparring_ai`), IA de súbditos con
  stickiness, frustracion y fuego distribuido, IA de torretas con first diver lock.
- **Vision e info**: Fog of War por equipo, arbustos, True Sight de torreta, recorte de datos
  enemigos en protocolo, pings tácticos, death recap, audio generativo con pista de calor de
  torreta incluida.

---

## 4. Las 12 ideas mas accionables (priorizadas)

| # | Idea | Origen | Aplicacion concreta en BOBA | Prioridad |
|---|---|---|---|---|
| 1 | El early advantage debe recompensarse pero no decidir la partida; los comeback tools importan mas cuando no hay oro | QGT 13.16, Feats of Strength, Dota 7.33/7.42 | Revisar reliquias de vida, reaparicion de torretas de nexo (parcial), escalado de super súbditos y timer de inhibidor | Alta |
| 2 | Evitar el "late-game sludge": cuando las partidas se estancan, acelerar el cierre en vez de sumar poder tardio | Dota 7.42, LoL 2026 (Nexus turrets 40%, súbditos mas frecuentes) | Rampa de oleadas y super súbditos; evitar partidas de 25+ minutos trabadas en el nexo | Alta |
| 3 | El poder debe estar en el campeon y las decisiones, no en sistemas colgados (items, augments persistentes) | Split 3 2024, ARAM Mayhem 2025/2026 | No meter augments al ARAM base; cualquier variante nueva va como `MatchRules` aparte | Alta |
| 4 | Menos efectos persistentes y mas impacto puntual para que la pelea sea legible | ARAM Mayhem 2025 | Auditar VFX de zonas y estados siempre activos; reforzar telegraphs de hechizos | Media |
| 5 | Disminuir la carga de conocimiento y la frustracion de mecanicas "robadas" o de informacion oculta | Mel Midscope 2026, Yuumi rework 2023 | Revisar mecanicas de Rick/Jester/Catch-o que dependan de info que el rival no puede leer | Media |
| 6 | Reglas de torreta simples y predecibles, con recompensa por empujar | LoL 2026 preview, Dota 7.42 (Glyph con cargas) | Hacer mas visible `Reinforced Armor` y el heat; evaluar "placas" sin oro (ventana de dano o recompensa de reliquia) | Media |
| 7 | Dar color y herramientas a quien esta muerto (espectar, death recap, timers) | Season 2 2025 (Death Screen), 2024 QoL | Extender death recap actual con tiempo de reaparicion y camera libre/espectador | Media |
| 8 | Comunicar objetivos y timers en el HUD en vez de depender de la memoria | 2024 QoL, Dota 7.33/7.38/7.40 | Banner y timer de reliquia, inhibidor y proxima oleada; ping de timer | Media |
| 9 | La curacion sostenida "bursta" degenera el juego: counterplay y costo de oportunidad | QGT 7/29, Milio 2023 | Reglas de diseno para Sorora y para las reliquias (evitar drain-tanking) | Media |
| 10 | Cada kit debe tener ejecucion confiable y una ventana clara de castigo | Milio 2023, Briar 2023, Yuumi 2023 | Checklist para Sorora y Pat'hovic antes de implementarlos | Media |
| 11 | Bots y sandbox como herramienta de aprendizaje y de test: mas capas y comportamento de equipo | Leveling Up Bots 2023, Brawl 2025 | Ampliar `step_sparring_ai` con roles, objetivos y dificultad | Media |
| 12 | Prototipar rapido, medir y estar dispuesto a borrar features grandes | Thunderdome/Brawl, Tower Rubble, Facets 7.36->7.41 | Usar `MatchRules` como feature flags y tests deterministas; no encariñarse con una mecanica | Baja |

---

## 5. Nota de uso

Esto es documentacion de investigacion, no una spec. Antes de implementar cualquier idea hay
que validarla contra las reglas de `AGENTS.md` (presupuesto de tick < 0.25 ms, cero allocs en
el hot path, snapshots < 1200 bytes, sin emojis, tests deterministas en `boba-sim`) y contra la
identidad del juego: **ARAM 3v3 rapido, legible y sin economia**.

---

## 6. Parte II: interfaz, HUD, menus y accesibilidad

Investigacion curada sobre como se diseñan interfaces, GUIs y menus de juegos, con foco en
principios aplicables a BOBA y en una auditoria concreta del cliente actual
(`crates/boba-client/src`). Las fuentes son libros que leen diseñadores de juegos, articulos
de NN/g y Laws of UX, Xbox Accessibility Guidelines (XAG), WCAG 2.2, Game Accessibility
Guidelines (GAG), charlas de GDC y galerias de UI. La bibliografia completa con URLs
verificadas esta en [`FUENTES-ui.md`](FUENTES-ui.md).

### Indice Parte II

| Archivo | Contenido |
|---|---|
| [`08-principios-ui-ux-para-juegos.md`](08-principios-ui-ux-para-juegos.md) | 10 heuristicas de Nielsen en juegos, tiempos de respuesta (0.1/1/10 s y 400 ms), carga cognitiva, leyes de UX, Three Reads, estetica vs usabilidad, microinteracciones y libros de referencia |
| [`09-hud-legibilidad-en-combate.md`](09-hud-legibilidad-en-combate.md) | Jerarquia del HUD, mapa de contraste medido, tamanos efectivos, color vs forma, timers de reliquia/oleada, death recap, tooltips, ping wheel y personalizacion |
| [`10-menus-navegacion-y-flujos.md`](10-menus-navegacion-y-flujos.md) | Mapa de pantallas, divulgacion progresiva, estados de boton, teclado/foco con XAG 112/113, confirmaciones y errores, carga/vacio/conexion, ajustes, sonido y lobby online |
| [`11-onboarding-accesibilidad-localizacion.md`](11-onboarding-accesibilidad-localizacion.md) | Onboarding (Hodent, TLOU), affordances, XAG/GAG/WCAG 2.2, texto y glifos, contraste, movimiento/flashes, auditoria i18n, pseudo-localizacion y protocolo de playtest |
| [`12-auditoria-ui-boba.md`](12-auditoria-ui-boba.md) | Auditoria priorizada (UI-01 a UI-43) con archivo:linea, referencia, riesgo y esfuerzo; fortalezas, matriz, plan por fases y criterios de aceptacion |
| [`FUENTES-ui.md`](FUENTES-ui.md) | Libros, articulos, estandares y charlas de la Parte II, con notas de verificacion de URLs |

### Las 10 ideas de UI mas accionables (priorizadas)

| # | Idea | Origen | Aplicacion concreta en BOBA | Prioridad |
|---|---|---|---|---|
| 1 | Toda la UI debe funcionar con teclado y tener foco visible; Esc siempre vuelve o cancela | XAG 112/113, WCAG 2.1.1/2.4.7 | Modelo de foco por pantalla + `ButtonState { Normal, Hover, Pressed, Focused, Disabled }` en `draw_button`; Esc = Back en Browser/HostSetup; Enter/Esc en Outcome | P0 |
| 2 | Los controles de host en Lobby no pueden parecer activos para invitados | Norman (affordances), XAG 115 | Chip read-only con candado o boton disabled real (`screens.rs:1962`) | P0 |
| 3 | Nada de fallbacks silenciosos ni errores en una linea sin wrap | NN/g errores (2023), XAG 115 | Validar puerto 1-65535 inline, errores con wrap junto al campo, conservar la IP al fallar, `save()` con error visible | P0 |
| 4 | Textos legibles y contrastados en todo estado y escala | XAG 101/102, WCAG 1.4.3/1.4.4 | Subir `faint` (3.10:1) y `muted` (4.47:1); piso de 12 px efectivos en HUD; tooltips a 15-18 px | P0 |
| 5 | Un solo idioma fuente: todo string visible sale de `Locale` | `AGENTS.md` i18n, XAG 101 | Migrar `NEXT`, `Toggle`/`Hold`, `[FORT]`, `K/D`, `ON/OFF`, `DEATH RECAP`, `(+AI)`, tags `SMART/IND/CLICK`; sumar glifos faltantes | P0 |
| 6 | El color nunca es la unica pista | XAG 102/103, WCAG 1.4.1, GAG | Gema de ulti llena/vacia + numero; estados como chips con icono; marcas de equipo; paleta daltonica opcional | P1 |
| 7 | El HUD recuerda los timers por el jugador | LoL 2024, Dota 7.38-7.40, doc 05 | Anillo/timer de reliquia desde `cooldown_ds`, countdown de inhibidor, evaluar `wave_timer_ds` en snapshot, tooltip de `Reinforced Armor` | P1 |
| 8 | Confirmar solo lo costoso, con etiqueta especifica; reset con alcance claro | NN/g confirmaciones (2018), XAG 115 | Confirmar Quit y Leave de host; reset por pestana y global con confirmacion; keybind conflict avisado | P1 |
| 9 | Estados de carga, vacio y error accionables dentro del flujo | Nielsen 1993, XAG 112/115 | Browser con Scanning/Done/Error, spinner barato, scroll si hay > 5 salas, estado vacio con botones; conexion con tiempo y Cancelar | P2 |
| 10 | Onboarding de 3 items y accesibilidad visual/auditiva barata | Hodent (GDC 2016), XAG 104/117/118 | Modal de primer arranque saltable, tips progresivos en sandbox, subtitulos de pings/reliquia y opcion "reducir flashes" | P1/P2 |

### Estado de la Parte II

Los documentos 08-12 son investigacion y auditoria: **no modifican codigo del juego**. Las
propuestas de la auditoria (doc 12) estan pensadas para implementarse en fases, respetando los
presupuestos de `AGENTS.md` (sin allocs en el hot path, snapshot < 1200 bytes, 0 warnings,
tests deterministas y capturas `--screenshot` en carpeta temporal).
