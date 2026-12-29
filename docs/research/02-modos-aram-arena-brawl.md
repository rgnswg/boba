# 02 - Diseno de modos: ARAM, Arena y Brawl

Lecciones sobre como Riot define la **identidad** de un modo, cuando conviene variarlo y cuando
no, y como se disenan modos cortos y de bajo riesgo. BOBA es un ARAM 3v3: este documento es el
mas directo para decidir que hacer (y que no hacer) con el modo principal y con variantes
futuras.

---

## 1. La identidad del modo es un contrato: "una sola linea, caos legible"

**Que hacen los grandes**: antes de agregar features definen que fantasia no se puede romper.
Para ARAM es "5v5 de campeones aleatorios chocando en una sola linea"; todo lo demas se evalúa
contra esa frase.

**Evidencia**:
- *Bringing Mayhem to ARAM (2025)*: "para nosotros ARAM es esa fantasia de 5v5 campeones
  aleatorios chocando en una unica linea... inyectar Mayhem directo en los campeones mantiene
  la sensacion de ARAM, pero con poderes nuevos y locos". Crearon una **cola separada** para
  ARAM: Mayhem para no tocar la experiencia clasica.
- *All Random, All Mid, Blind Bridge (2025)*: tras la experiencia de Bridge of Progress
  aprendieron que "cuando hacemos demasiados cambios al mapa o al gameplay le sacamos lo que
  hace a ARAM, ARAM". Su objetivo con los mapas nuevos fue "cambios sutiles... la misma casa
  con una mano de pintura nueva". Howling Abyss no se toco ("si no esta roto, no lo arregles").
- *State of Modes 2023*: el "tower rubble" (escombros de torreta) fue la change mas divisiva:
  las encuestas del update ARAM fueron positivas, pero el rubble no; "cambio el foco del
  combate a los choke points y la vision, lejos del push-and-pull de teamfights que la gente
  juega ARAM". Lo scale back/revierto.

**Aplicacion a BOBA**:
- El contrato de BOBA deberia escribirse en el README o en `docs/`: **3v3, una linea, sin
  economia, partidas cortas, legible**. Cualquier idea nueva se evalua contra eso.
- BOBA ya esta muy cerca del "Howling Abyss" de LoL: un mapa, 10 campeones, reglas simples.
  No agregar minions especiales, monstruos neutrales ni cambios de mapa al ARAM base sin una
  razon fuerte. Si se prueba, que sea un `MatchRules` o `MapId` nuevo, no un reemplazo.
- `rules.rs` ya permite exactamente esto: `ARAM_3V3`, `ARAM_5V5`, `URF_3V3`,
  `DEATHMATCH_3V3`. Usar ese patron para cualquier experimento (por ejemplo, "Mayhem" o
  "Brawl" de BOBA) en vez de mutar el preset base.

**Prioridad**: Alta (principio rector).

---

## 2. Variedad de mapa: cambios chicos, no reinvenciones

**Que hacen los grandes**: meten variedad visual y pequenas diferencias de terreno para que
distintos campeones tengan chances, sin cambiar el flujo del modo.

**Evidencia**:
- *All Random, All Mid, Blind Bridge (2025)*: dos mapas nuevos con diferencias leves: portales
  centrales para engage/disengage, carril central mas ancho con paredes transparentes para
  brawlers, un alcove con una Power Flower que "da ventajas situacionales chicas sin cambiar el
  pacing ni el resultado de las peleas"; seleccion de mapa **aleatoria** decidida en la carga.
- *ARAM: Mayhem / Balance*: los augments que solo sirven en un modo (por ejemplo, tomar un
  portal en la base enemiga te corona) pueden existir, pero se identifican como tales.
- *State of Modes 2023*: Tower rubble: si el terreno empieza a dictar las peleas mas que el
  push-and-pull, se pierde la identidad.

**Aplicacion a BOBA**:
- BOBA tiene un solo mapa (`MapId::AramBridge`). Un segundo mapa o variante de terreno es
  costoso (geometria procedural en `map.rs` + `map_render.rs` + pathfinding + visibilidad), y
  el retorno es sobre todo variedad visual. **Baja prioridad** frente a kits y sistemas.
- Si se hace una variante, que sea un `MapId` nuevo con diferencias chicas y medibles (por
  ejemplo, un alcove con reliquia central), no una reinvencion del puente.
- Cuidado con los "choke points": BOBA es un puente angosto; agregar obstaculos que corten la
  linea puede convertir las peleas en guerras de rangos y vision, justo lo que Riot aprendio a
  evitar en ARAM.

**Prioridad**: Baja.

---

## 3. ARAM: opciones consistentes y levers de balance que no sean solo dano

**Que hacen los grandes**: en ARAM el 80% de los problemas viene de la seleccion aleatoria y
del sesgo poke/enchanters. Riot reemplazo rerolls inconsistentes por Champion Cards (2 opciones
al inicio, lo no elegido va a la banca del equipo) y balancea campeones con stats secundarios
(tenacity, ability haste) en vez de solo dano, con topes para no degradar la experiencia.

**Evidencia**:
- *All Random, All Mid, Blind Bridge (2025)*: con rerolls "podias tener de 5 a 15 campeones,
  con promedio ~10"; Champion Cards da 2 opciones en los primeros 10 s y lo no elegido va a la
  banca del equipo. Consideraron dar siempre 3 opciones pero "asi la gente podria tener
  campeones demasiado seguido".
- *State of Modes 2023*: balancean a los campeones de ARAM individualmente con modificadores
  de stats (tenacity, ability haste) "para ayudar a campeones sin darles solo ajustes de dano
  base"; quieren poner **limites a cuanto se puede mover cada palanca** porque "mover
  demasiado en una direccion degrada la experiencia de un campeon, sobre todo en nerfs".
- *Augmentmaxxing (2026)*: los Traits homogenizaron builds y taparon a los campeones; ademas
  hacian que cada partida se pareciera a las demas. Reintrodujeron las ideas buenas como
  augments individuales.

**Aplicacion a BOBA**:
- BOBA no tiene seleccion aleatoria (se elige campeon en el lobby/sandbox), asi que el
  problema equivalente es la **diversidad de composiciones**: en 3v3, un equipo sin frontline
  o sin dano sostenido puede sentirse perdido. Con solo 10 campeones y roles fijos, la
  seleccion de campeon es la principal palanca de salud del modo.
- **Levers de balance en BOBA** (sin oro): stats base por campeon (`ChampionMeta::base_stats`),
  cooldowns/duraciones en `champions/*.rs`, `ghosted_passive`, `radius` y `height_scale`.
  Preferir retoques de stats secundarios (movilidad, radios, windup) antes que solo numeros de
  dano. Poner topes claros: si un campeon necesita +30% de dano para ser viable en ARAM, el
  problema es de kit, no de numero.
- Si algun dia hay un "modo caos" con bendiciones/augments, que no toque al ARAM base y que
  cada bendicion **empodere el kit** del campeon en vez de ser un efecto generico para todos.

**Prioridad**: Media.

---

## 4. Augments y sistemas de poder temporal: cuando suman y cuando no

**Que hacen los grandes**: los augments existen para abrir estilos de juego creativos, pero
cuando hay 10 jugadores en una pelea se vuelven un problema de legibilidad; y cuando un sistema
de sinergia es demasiado fuerte, homogeneiza las builds.

**Evidencia**:
- *Bringing Mayhem to ARAM (2025)*:
  - Un ingeniero y un disenador armaron un prototipo en **dos dias**: "agarren los augments de
    Arena y metanlos en ARAM"; el prototipo fue emocionante de entrada.
  - En Arena hay 1-2 rivales; en ARAM hay 10 campeones. Los augments con efectos
    **persistentes** (siempre activos) eran "un diagrama de Venn constante": quitaron los
    persistentes y a los autocaste los hicieron **mas raros pero mas contundentes**.
- *Augmentmaxxing (2026)*:
  - Trait system: homogenizo builds (muchos augments llevaban a la misma fantasia), homogenizo
    las partidas (siempre aparecia alguno de esos augments), tapo a los campeones y dejo a los
    augments individuales flojos. Lo sacaron.
  - Filosofia de balance: "el balance y el tuning son un medio para una experiencia divertida,
    no un estado estricto que mantener"; reglas: cada campeon deberia tener una build fuerte
    para buscar, ninguno deberia lograrla siempre, y la build no deberia ser el unico
    determinante de la victoria.
- *Arena (2023)*: los Cameos (campeones invitados que intervienen una ronda) se crearon porque
  con solo 4 arenas los jugadores se movian igual cada ronda y las mismas zonas eran
  importantes. Buscaban variacion sin sistema nuevo permanente.

**Aplicacion a BOBA**:
- **No meter augments al ARAM base de BOBA.** El juego es valioso justamente por ser chico y
  legible; un sistema de power-ups por partida multiplicaria el conocimiento necesario y
  atacaria la identidad.
- Si se quiere explorar esa fantasia, que sea un modo experimental aislado (por ejemplo
  `MatchRules` con una bendicion global y una UI propia) y medir legibilidad primero:
  maximo un efecto persistente a la vez, impacto en momentos claros.
- La leccion de "variacion sin sistemas nuevos" se puede aplicar barato: que las reliquias de
  vida o los arbustos generen decisiones cambiantes, en vez de agregar una mecanica nueva.

**Prioridad**: Baja para BOBA core; Media como idea de modo futuro.

---

## 5. Brawl: el modo "team deathmatch" de bajo riesgo

**Que hacen los grandes**: crearon un modo corto (~10 min), sin torretas ni nexo, con un
marcador de equipo de 250 de vida. Cada logro chico (bajar a un campeon, empujar súbditos al
portal rival) **baja de inmediato la vida del equipo enemigo**. Nacio en un game jam interno
("Thunderdome") y su objetivo era doble: dar a veteranos una entrada rapida a la accion y a
jugadores nuevos una forma de probar campeones sin la presion de Summoner's Rift.

**Evidencia**:
- *Get Ready to Brawl (2025)*: "Brawl esta disenado para ser un modo rapido... moris, peleas,
  empujas y ganas"; "sin torretas, sin nexo. Solo pelear, empujar, repetir. Cada pequena
  victoria dana inmediatamente al equipo enemigo". 250 de vida de equipo; takedown a campeon =
  5 de dano; takedown a súbdito = 1; cada súbdito empujado al portal rival = 1. Mapa chico y
  ancho para volver rapido a la accion. Brawl permite **elegir campeon** (a diferencia de
  ARAM), lo que resuelve a quienes quieren practicar un campeon puntual.

**Aplicacion a BOBA**:
- BOBA ya tiene `DEATHMATCH_3V3` en `rules.rs`: sin oleadas, respawn 4-12 s, primera a 15
  kills. Es el mismo nicho que Brawl, y ya sirve como modo de practica.
- Idea concreta para `DEATHMATCH_3V3`: agregar un marcador de equipo con vidas o "puntos de
  presion" que baje tambien por empujar oleadas (hoy `enable_waves = false`). Se podria tener
  un preset "Brawl 3v3" con oleadas activas y victoria por vidas de equipo, mostrando el
  progreso en el HUD. Bajo costo en `boba-sim` (nuevo `VictoryCondition` y evento) y alto
  valor para variedad.
- El otro aporte de Brawl es de diseno: **cada accion chica tiene que verse en el marcador**.
  En ARAM BOBA eso se traduce en feedback inmediato de dano a estructuras y reliquias, no solo
  el numero de kills.

**Prioridad**: Media (variante barata en `MatchRules`).

---

## 6. Arena: rondas, salida temprana y eventos para diversidad de campeones

**Que hacen los grandes**: Arena nacio para "poner al jugador en accion mas rapido, forzarlo a
responder a power-ups enormes y tentarlo con tonterias". Cosas interesantes para BOBA:

- **Honorable Exits**: si perdes, podes salir y encolar otra partida; reduce el estres de
  "quedar atrapado en una partida perdida".
- **Eventos de temporada**: `3x6` (3 por equipo, 6 equipos) se creo para que campeones que no
  sirven en 2v2 encuentren lugar en composiciones mas amplias.
- **Power Flowers**: en Arena pusieron una flor central que da heal/shield, y cuando quedas en
  desventaja numerica el efecto **aumenta**, pensada para "comebacks emocionantes".
- **Augments**: en 2026 agregaron niveles de augment y la posibilidad de **reemplazar** un
  augment que ya no sirve, para pivotar builds. En ARAM Mayhem directamente reemplazaron
  traits por augments individuales.
- **Bravery / Swift Arena**: variantes para quien quiere azar o menos tiempo.

**Evidencia**:
- *Arena (2023)*: Honorable Exits; "asi no quedas atrapado en la partida hasta el final".
- *Leveling Up Arena (2026)*: 3x6; Bulwark Blossom "te da un gran heal y shield que aumenta
  cuando estas en desventaja numerica, para comebacks"; reemplazo/nivelacion de augments para
  pivotar; Petricite Grove con bombas de mineria que se pueden empujar.
- *Arena - The Grand Reckoning (2025)* y *Arena Round Three (2024)*: focus en QoL,
  espectadores, rendicion y ajustes de balance.

**Aplicacion a BOBA**:
- **Salida temprana**: BOBA ya tiene rendicion (`World::surrender`). Verificar que en online y
  sandbox sea facil y no penalize; considerar un flujo de "fin de partida -> volver al lobby
  rapido" para reducir friccion en sesiones de ARAM cortas.
- **Comeback via desventaja numerica**: es una idea directamente transferible a BOBA. Las
  reliquias de vida podrian curar un porcentaje mayor al equipo que tenga menos campeones vivos
  o menos estructuras en pie, en vez de dar siempre 15%. Esto crea una mecanica de comeback
  organica sin oro y sin monstruos. Ver [`03-ritmo-comeback-snowball.md`](03-ritmo-comeback-snowball.md).
- **"Pivotar" en BOBA**: sin items no hay builds que pivotar, pero el sandbox permite cambiar
  de campeon (`set_champion`, `swap_champion_keep_state`) manteniendo estado; cuidar que el
  cambio se sienta fluido y util para practicar.

**Prioridad**: Media/Alta para la reliquia con bonus por desventaja; Baja para el resto.

---

## Fuentes

- Riot Mindoori, Riot Rioul, Riot Wick, `/dev: Bringing Mayhem to ARAM` (2025-10-06):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-bringing-mayhem-to-aram/>
- Riot Phlox, `/dev: Augmentmaxxing ARAM: Mayhem` (2026-05-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-augmentmaxxing-aram-mayhem/>
- Modes Team, `/dev: All Random, All Mid, Blind Bridge` (2025-06-09):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-all-random-all-mid-blind-bridge/>
- Riot Maxw3ll, `/dev: State of Modes 2023` (2023-02-16):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-state-of-modes-2023/>
- Riot, `/dev: Get Ready to Brawl` (2025-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-get-ready-to-brawl/>
- Riot, `/dev: Arena` (2023-06-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-arena/>
- Riot, `/dev: Leveling Up Arena` (2026-04-14):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-leveling-up-arena/>
- Riot, `/dev: Arena - the Grand Reckoning` (2025-02-07):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-arena-the-grand-reckoning/>
- Riot, `/dev: Arena Round Three` (2024-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-arena-round-three/>
