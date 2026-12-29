# 05 - Claridad, legibilidad y feedback

En un ARAM todo pasa en una sola linea y con 6 campeones (10 en el modo 5v5) en pantalla al
mismo tiempo. Riot y Valve aprendieron que cuando la pelea no se entiende, el jugador no
importa cuanto haya mejorado el balance: va a sentir que murio por "algo" raro. Este documento
junta principios de legibilidad, anuncios, timers y comunicacion, con lo que BOBA ya tiene y lo
que falta.

---

## 1. Los efectos persistentes son el enemigo numero uno de la legibilidad

**Que hacen los grandes**: en modos con mucha gente peleando en poco espacio, eliminan los
efectos "siempre activos" que hay que rastrear visualmente y convierten esos mismos efectos en
momentos puntuales mas fuertes.

**Evidencia**:
- *Bringing Mayhem to ARAM (2025)*: describen el problema de claridad al portar augments de
  Arena a ARAM (1-2 rivales en Arena vs 10 campeones en ARAM). Los augments con efectos
  persistentes "se volvian muy cansadores de rastrear"; el ejemplo de Center of the Universe
  (estrellas orbitando) superpuesto con todos los demas anillos era "un diagrama de Venn
  constante". Solucion: **remover los efectos persistentes** y a los augments de autocast
  **bajarles la frecuencia pero subirles el impacto**, para que las peleas sigan legibles.
- *League of Legends Classic (2026)*: aun en un modo que vuelve a un ritmo mas lento, hicieron
  mejoras puntuales de **readability** (iluminacion, sombras, texturas) para la claridad en
  peleas "high octane".
- *ARAM: Mayhem 2026*: cuando los Traits acaparaban toda la atencion, el jugador dejaba de leer
  a los campeones. Menos sistemas encima del campeon = mas lectura de la pelea.

**Aplicacion a BOBA**:
- Hacer una auditoria de VFX de efectos **persistentes** (auras, zonas, escudos, marcas de
  pasiva) en `crates/boba-client/src/vfx.rs` y `map_render.rs`:
  - cada campeon deberia tener como maximo **1** efecto persistente visible a la vez;
  - los efectos de zona (por ejemplo el portal hipnotico de Rick o las trampas de Pyra/Jester)
    deben leerse por **borde + color + duracion**, no por acumulacion de particulas;
  - los windups de hechizos y autoataques (que en BOBA ya existen en el sim) tienen que tener
    un telegraph visible en el suelo o sobre el campeon, con la misma convencion de color para
    "va a golpear" en los 10 kits.
- Regla de ritmo visual: si dos VFX compiten en el mismo pixel, el que **hace dano ahora**
  (skillshot, windup, torre) tiene prioridad sobre el decorativo o el aura.
- Cuidado especial con los arbustos: BOBA ya muestra "HIDDEN IN BUSH" en el HUD
  (`hud_in_bush` en `i18n/en.rs`). Verificar que el rival tambien pueda inferir la perdida de
  vision sin que sea un bug visual (hierba que se dobla, silueta tenue, etc.).
- Herramientas baratas: `--screenshot` y tests de render permiten comparar capturas antes y
  despues de cambios de VFX sin depender del ojo.

**Prioridad**: Alta (auditoria de VFX, sobre todo pensando en 3v3 y 5v5).

---

## 2. Anunciar en el HUD en vez de depender de la memoria

**Que hacen los grandes**: sacan carga cognitiva del jugador anunciando objetivos, timers y
estados en el HUD, en vez de obligarlo a calcular o recordar.

**Evidencia**:
- *LoL 2024 Split 3 QoL (2024-09-10), Objective Announcements*: agregaron un banner cuando un
  objetivo epico esta disponible "para aumentar la visibilidad de cuando los objetivos epicos
  estan activos y reducir la carga de timers y pings en el chat". En el mismo espiritu:
  recordatorio para gastar pociones, alerta cuando salias de base sin comprar, y cola de items
  visible en el HUD.
- *Dota 7.38 (2025)*: el estado de Roshan en el minimapa muestra si esta vivo/muerto y un
  **timer hasta el respawn garantizado**; *Dota 7.39/7.40*: icono y timer de Tormentor
  pingable en el minimapa. *Dota 7.41 (2026)*: icono de UI que muestra que parametros de una
  habilidad escalan con nivel y cual es el valor actual.
- *LoL Classic (2026)*: roster inicial de 60 campeones "para que volver sea una experiencia mas
  suave" y no haya que ir a leer habilidades de 100+ campeones.

**Aplicacion a BOBA**:
- **Ventaja de BOBA**: 10 campeones es un roster chico y legible, como la idea de Classic.
  Mantener esa restriccion: cualquier campeon nuevo multiplica el costo de lectura para todos.
- BOBA ya tiene el dato de reliquia en el snapshot (`NetRelic { available, cooldown_ds }` en
  `boba-protocol/src/lib.rs`, enviado en `WorldSnapshot::relics`), pero el minimapa solo dibuja
  un punto cuando esta activa (`minimap.rs`, "subtle emerald dots when active"). **Falta el
  timer**: mostrar en HUD/minimapa el tiempo restante de cada reliquia (por ejemplo un anillo
  de progreso o segundos al pasar el mouse/estar cerca). Costo casi nulo en sim y red, alto
  valor de claridad.
- **Timer de proxima oleada**: `World::wave_timer` y `wave_number` existen en `boba-sim`
  (`world/mod.rs`) pero no viajan en el snapshot. Evaluar agregarlos (o derivarlos de
  `match_time_secs` con la regla del `MatchRules`) para mostrar "proxima oleada en X s" y
  "oleada N" en el HUD. Si se agrega, cuidar el presupuesto de 1200 bytes del snapshot:
  `wave_timer` cabe en 1-2 bytes o se calcula en el cliente.
- **Estado de estructuras**: mostrar en el scoreboard/HUD el estado de la cadena
  `Torreta exterior -> Inhibidor -> Torretas de Nexo -> Nexo` (incluso si estan
  invulnerables) y el timer del inhibidor caido (`INHIBITOR_RESPAWN_DURATION = 90 s`). Hoy el
  HUD tiene `hud_invulnerable_tag` al apuntar, pero no un resumen permanente.
- **Estados de torreta**: comunicar `Reinforced Armor` (66.6% de reduccion sin súbditos) y
  `Warming Up` (heat que sube por disparo a campeon y decae a los 5 s) con un icono/VFX/audio
  inconfundible. El audio ya tiene una "pista de calor" de torreta; verificar que el jugador
  entienda que significa. Un tooltip en la torreta o en el scoreboard con una linea basta.
- **Numeros exactos**: `hud_hold_shift` ("Hold [Shift] for exact numbers") ya existe; asegurar
  que los tooltips de hechizos muestren un rango claro de comportamiento base y que las
  pasivas tengan una linea de descripcion en el HUD de campeon.

**Prioridad**: Alta (timer de reliquia + timer de oleada + estado de estructuras).

---

## 3. El tiempo muerto tambien es juego: pantalla de muerte y recap

**Que hacen los grandes**: cuando el jugador muere, lo tratan como una fase de la partida, no
como una pantalla gris que hay que aguantar. Le dan informacion util y algo que mirar.

**Evidencia**:
- *LoL Season 2 Gameplay Preview (2025), Death Screen*: "chau pantalla gris, hola pantalla un
  poco menos gris"; agregaron una UI para **espectar a un companero** y "cambiar de canal"
  mientras esperas el respawn, alineada con lo que la gente ya hacia (mirar el mapa, pingear).
- *LoL 2024 Split 3 QoL*: recordatorios proactivos ("Drink me!" para pociones sin usar al
  salir de base; alerta al olvidarse de comprar items). El principio: el juego te ayuda en el
  momento en que te olvidaste de algo, sin jugar por vos.
- *Dota 7.33*: la forma de mostrar informacion nueva (portales, runas, watchers) fue gradual y
  acompanada de iconos en el mapa; *Dota 7.38* muestra "vivo, muerto, o quizas vivo" para que
  el jugador no tenga que adivinar.
- *Brawl*: cada punto de progreso se ve en el marcador; morir es una pausa corta para volver.

**Aplicacion a BOBA**:
- BOBA ya tiene un **Death Recap** ("SCROLL OF THE FALLEN (LAST 12s)" en `ui.rs`) con duracion
  de pelea, tiempo de CC, fuentes de dano (fisico/magico/verdadero) y tips contextuales
  (`recap_tip_turret`, `recap_tip_minions`, `recap_tip_cc`, etc.). Es mas de lo que tenia LoL
  en sus inicios y encaja perfecto con el sandbox.
- Mejoras de bajo costo:
  1. En la pantalla de muerte, mostrar **tiempo restante de respawn** ya (existe
     `hud_respawning_in` y `respawn_timer` en el snapshot, y se dibuja en el HUD). Verificar
     que el recap y el timer aparezcan juntos y centrados, no solo en una esquina.
  2. **Espectar aliados** mientras estas muerto (o al menos paneo libre de camara): en 3v3
     las peleas se definen en pocos segundos; poder ver a tus companeros ayuda a aprender y
     mantiene al jugador en la partida. Costo medio: hay que revisar `camera.rs` y el input de
     camara muerta.
  3. **Consejo accionable** en vez de generico: los tips actuales son buenos; agregar uno de
     "mira el timer de reliquia" o "espera a tu oleada antes de empujar torreta" con una
     condicion real del sim (por ejemplo, si moriste con `Reinforced Armor` activo).
  4. No mostrar informacion del enemigo que el protocolo ya oculta (ult_cd enemigo siempre 0,
     niebla de guerra respetada). El recap debe construirse solo con `CombatEvents` que el
     cliente ya recibio.

**Prioridad**: Media (timer de respawn ya existe; espectar aliados es Media; tips extra Baja).

---

## 4. Pings: pocos, claros, con limite y con contexto

**Que hacen los grandes**: usan pings simples, con limite anti-spam y cada vez mas integrados
al contexto del mapa (pingear un timer o un objetivo, no solo una posicion).

**Evidencia**:
- *LoL 2024 Split 3 QoL*: las mejoras de anuncios de objetivos buscan justamente "reducir la
  carga de timers y pings en el chat"; el HUD avisa por vos lo que antes se pingeaba.
- *Dota 7.39/7.40*: agregan icono y **timer de Tormentor pingable** en el minimapa.
- *Dota 7.33*: Watchers y runas se marcan en el mapa; la comunicacion de intencion es parte
  del diseno del mapa, no un chat aparte.

**Aplicacion a BOBA**:
- BOBA tiene 4 pings (`PingKind`: `OnMyWay`, `Danger`, `Assist`, `Missing`) con rueda radial
  (`pick_ping_wheel_selection` en `ui.rs`), sonido propio y relay por equipo en el servidor
  con limite de **5 pings cada 6 s** (`boba-server/src/lib.rs`, `SendPing`). Esta muy bien.
- Ideas:
  - Ping **contextual sobre la reliquia**: si el cursor esta sobre una reliquia, el ping dice
    "Reliquia en X s" en vez de solo "On my way"; lo mismo para torretas (estado y
    vulnerabilidad) e inhibidor ("reaparece en X s").
  - Feedback local cuando el servidor descarta un ping por rate limit: hoy el jugador no
    recibe aviso; un mini icono/parpadeo de "enfriamiento" evita que piense que esta roto.
  - En `DEATHMATCH_3V3` (sin oleadas) el ping "Missing" puede sobrar; en ARAM, sumar un ping
    de "empujar" o "defender" podria ser mas util. No pasar de 4-6 tipos: la rueda tiene que
    seguir siendo recordable.
- Asegurar que los pings se dibujen tambien en el minimapa y tengan un tiempo de vida visible
  (no dejar rastros permanentes que ensucien la pantalla).

**Prioridad**: Media (ping contextual de reliquia/estructura y feedback de rate limit).

---

## 5. Lo que se muestra y lo que no: transparencia con anti-cheat

**Que hacen los grandes**: hay una linea explicita entre informacion publica (timers,
objetivos, estado de estructuras) y privada (cooldowns enemigos, vision). Cuando algo es
publico, lo muestran bien; cuando es privado, no lo filtran ni por accidente.

**Evidencia**:
- *AGENTS.md de BOBA (seccion 4)* ya fija la regla: snapshots filtrados por `TeamVision`,
  `ult_cd` enemigo siempre 0, nunca mostrar rango de torreta enemiga ni cooldowns enemigos en
  online.
- *LoL 2024 Split 3 QoL*: transparencia en precios/cola de items y recordatorios, no en
  informacion tactica del rival.
- *Dota 7.38*: Roshan muestra estado probabilistico y timer garantizado, no la posicion exacta
  si no se tiene vision de el.

**Aplicacion a BOBA**:
- Al agregar timers al HUD, verificar que sean **globales/publicos** (respawn de inhibidor,
  recarga de reliquia, proxima oleada, estado de estructuras). No exponer timers de hechizos
  enemigos ni CDs de ulti enemiga, ni siquiera en el scoreboard.
- En sandbox offline se puede mostrar mas (rangos de torreta enemiga, timers internos);
  en online, respetar la misma API de snapshot filtrado. Revisar que cualquier campo nuevo en
  `WorldSnapshot` pase por el filtro de equipo del servidor.
- Tests: agregar tests de protocolo que verifiquen que un snapshot de equipo azul no contiene
  `ult_cd` enemigo distinto de 0 y que unidades fuera de vision no viajan.

**Prioridad**: Media/Alta (especialmente cuando se agreguen timers al snapshot).

---

## 6. Checklist de claridad para nuevas features

- [ ] La mecanica se explica en una linea de HUD/tooltip?
- [ ] Tiene telegraph visual y/o sonoro antes de hacer dano?
- [ ] El efecto persistente se puede reemplazar por uno puntual?
- [ ] El timer/estado se comunica sin depender de memoria ni de pings?
- [ ] El rival puede leer que le paso (VFX de impacto, sonido, recap)?
- [ ] La info nueva es publica o privada, y el filtro del servidor la respeta?
- [ ] Se ve bien en `--screenshot` con 6 campeones y oleada completa?
- [ ] No se agregan colores/iconos que se confundan con los existentes?

---

## Fuentes

- Riot Mindoori, Riot Rioul, Riot Wick, `/dev: Bringing Mayhem to ARAM` (2025-10-06):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-bringing-mayhem-to-aram/>
- Riot Phlox, `/dev: Augmentmaxxing ARAM: Mayhem` (2026-05-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-augmentmaxxing-aram-mayhem/>
- Riot Yina, `/dev: League of Legends Classic` (2026-07-14):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-league-of-legends-classic/>
- Riot, `/dev: 2024 Split 3 Gameplay Changes` (2024-09-10):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2024-split-3-gameplay-changes/>
- Riot, `/dev: Season 2 Gameplay Changes Preview` (2025-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-season-2-gameplay-changes-preview/>
- Valve, notas 7.38 "Wandering Waters" (2025-02-19): <https://www.dota2.com/patches/7.38>
- Valve, notas 7.39 (2025-05-22) y 7.40 (2025-12-16): <https://www.dota2.com/patches/7.39>,
  <https://www.dota2.com/patches/7.40>
- Valve, notas 7.41 (2026-03-24): <https://www.dota2.com/patches/7.41>
- Valve, notas 7.33 "New Frontiers" (2023-04-20): <https://www.dota2.com/patches/7.33>
