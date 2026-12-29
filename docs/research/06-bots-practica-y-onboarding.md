# 06 - Bots, practica y onboarding

BOBA es un juego chico con una gran ventaja: se puede practicar sin servidor, contra bots y
en sesiones cortas. Este documento recopila lo que LoL y Dota 2 aprendieron sobre bots,
practica de bajo riesgo y primeros pasos, y lo traduce a las herramientas que BOBA ya tiene
(`Practice Sandbox`, bots de lobby, IA de sparring, pausa, cambio de campeon, surrender,
Death Recap, i18n).

---

## 1. Los bots no son relleno: son una herramienta de aprendizaje

**Que hacen los grandes**: tratan a los bots como una via para que jugadores nuevos o con
amigos puedan entrar al juego "de verdad" sin la presion de PvP, con comportamiento de equipo
y dificultad escalable. LoL invirtio en un equipo dedicado y en un **sistema de Arboles de
Comportamiento** reutilizable por campeon y por modo, en vez de scripts sueltos por campeon.

**Evidencia**:
- *Leveling Up Bots (2023-04-28)*:
  - Data de Riot: sin importar cuantas partidas en Co-op vs AI jugara un jugador nuevo antes
    de entrar a PvP, esas partidas **no mejoraban sus chances de ganar**. El aprendizaje no se
    transferia; hacia falta un entorno mas representativo.
  - Objetivos del proyecto: bots que hagan jungla, gankeen y tomen dragones; **IA de equipo**
    para que los bots trabajen de forma estrategica y cohesive; bots que se adapten a cambios
    de meta; pool de campeones amplio; bots que **escalen a la habilidad del jugador**; y una
    base tecnica editable con herramientas para que disenadores iteren rapido.
  - Enfoque: Behavior Trees con sub-arboles para pelear, escapar, moverse, junglear, comprar,
    subir hechizos, etc., evaluados por prioridad. Permite reutilizar logica entre 163
    campeones y varios modos sin escribir un script por campeon.
- *Get Ready to Brawl (2025)*: el modo nacio para veteranos que quieren accion rapida y para
  nuevos que quieren probar campeones sin la presion de Summoner's Rift; en Brawl se **elige
  campeon** (a diferencia de ARAM).
- *Dota "Tinkering With Turbo" (2023)*: la interfaz de seleccion muestra **cuantos jugadores ya
  eligieron** cada heroe; la seleccion aleatoria no se revela al enemigo; y se sacan
  privilegios artificiales al pick aleatorio.

**Aplicacion a BOBA**:
- BOBA ya tiene una base notable:
  - **IA de sparring** (`step_sparring_ai` en `world/ai.rs`): cada 12 ticks, los campeones no
    humanos chequean peligro de torreta, buscan reliquia o retiran si estan a <32% HP, y si no
    pelean buscan objetivos visibles. Es una IA ligera y determinista, en linea con el
    presupuesto de tick.
  - **Bots en lobby**: `host_fill_bots` y `lobby_bots_*`; al salir de una partida online, un
    bot toma el campeon (`leave_body_online`). La IA de equipo ya existe en estado embrionario.
  - **Sandbox offline**: `PRACTICE SANDBOX (OFFLINE)` en el menu principal, con F2 para
    prender/apagar sparring AI (`hud_ai_toggle`), pausa, cambio de campeon en base o muerto
    (`picker_locked`), cambio de equipo.
- Proximos pasos concretos, en orden de costo/beneficio:
  1. **Hacer que los bots usen los 10 kits**: hoy `step_sparring_ai` mueve y auto-ataca /
     lanza habilidades basicas? Verificar en `ai.rs` que cada bot use Q/W/E/R con un criterio
     simple (rango, cooldown, mana, enemigo visible) y que no dependa de un script por
     campeon. Un `match champion` minimo con distancias y una tabla de rangos por hechizo
     alcanza; el objetivo es que un jugador nuevo vea "un campeon jugando", no un dummy que
     camina.
  2. **Roles simples de 3v3**: tanque/frontline busca pelear cerca de la oleada y absorber para
     el equipo; ranged/caster mantiene distancia y no se mete bajo torreta; support prioriza
     curar/escudar al aliado mas herido. Se puede derivar de `ChampionRole` (`ChampionMeta`)
     sin sistema nuevo.
  3. **Dificultad escalable**: un slider Simple/Normal/Dificil en sandbox y lobby que ajuste
     (a) tiempo de reaccion (cada cuantos ticks piensa), (b) precision de skillshots, (c) si
     usa reliquias, (d) agresividad. Barato en sim: solo afecta al AI, no a los stats.
  4. **No romper el determinismo**: la IA debe usar la RNG determinista de `boba-sim` y no
     `HashMap` iteration; los bots son parte del tick a 60 Hz y entran en el presupuesto
     < 0.25 ms con 60 unidades. Con `tick % 12` ya se piensa a 5 Hz, buen patron a mantener.
  5. **Bots para cubrir desconexiones**: ya existe el takeover al salir; verificar que el bot
     tome decisiones razonables (comprar/volver a base no aplica, pero si usar reliquias,
     defender bajo torreta y no quedar mirando al infinito).

**Prioridad**: Media (bots usables para aprender y testear kits); Alta si se apunta a que un
jugador nuevo pueda jugar 3v3 completos contra bots sin servidor.

---

## 2. Practica de bajo riesgo: sandbox, modos cortos y "entrar en accion rapido"

**Que hacen los grandes**: ofrecen un lugar sin presion para aprender, con acciones acotadas
y feedback inmediato; y modos cortos (10-15 min) para probar campeones.

**Evidencia**:
- *Arena (2023)*: su objetivo declarado era "poner al jugador en accion mas rapido, forzarlo a
  responder a power-ups enormes y tentarlo con tonterias" (2v2 en rondas cortas).
- *Brawl (2025)*: partida corta sin torretas ni nexo, con un marcador de equipo que baja con
  cada logro; se elige campeon. Disenado explicatamente como entrada rapida para nuevos y
  veteranos.
- *LoL 2024 Split 3 QoL*: item queuing, alertas cuando te olvidas de comprar o de usar
  pociones: el juego **detecta el error tipico del novato** y lo recuerda sin bloquearlo.
- *LoL Classic (2026)*: roster inicial de 60 campeones (no 160+) y pagina por defecto pensada
  para evitar frustracion al volver. Menos cosas que leer antes de jugar.
- *Dota 7.36 (2024)*: despues de introducir Facets/Innates, extendieron el **tiempo de
  estrategia** al inicio de partida para que los jugadores tuvieran tiempo de leer y decidir.

**Aplicacion a BOBA**:
- BOBA ya ofrece: sandbox offline, host local con bots, modos `ARAM_3V3`, `ARAM_5V5`,
  `URF_3V3`, `DEATHMATCH_3V3`, cambio de campeon en pausa, surrender, i18n EN/ES, settings
  completos (sensibilidad/teclas/UI/audio).
- Mejoras de onboarding con poco codigo:
  1. **Sandbox como tutorial implicito**: al entrar por primera vez al sandbox, mostrar una
     linea de ayuda contextual ("F2: bots", "TAB: scoreboard", "Shift: numeros exactos",
     "Click derecho en minimapa: moverte"). Ya existen las strings (`hud_tab_scoreboard`,
     `hud_ai_toggle`, `hud_hold_shift`, `bind_ping_wheel`); falta un cartel de primeros pasos
     que no vuelva a aparecer.
  2. **Recordatorios contextuales** (leccion LoL QoL): si el jugador sale de base con poca
     vida y la reliquia esta lista, o si esta muriendo por dano de torreta y hay oleada
     enemiga viva, un aviso breve en el HUD. El Death Recap ya da tips despues de morir; un
     aviso **antes** es aun mejor.
  3. **Preset recomendado para nuevos**: en el menu de host/lobby, marcar `ARAM_3V3` y
     `CHAMP SWAP: ON` / `3v3 BOTS: ON` como opciones por defecto claras; aislar `URF_3V3`
     como "caos/rapido" para no confundir el ritmo base.
  4. **`DEATHMATCH_3V3` como modo de practica de pelea**: sin oleadas, respawn 4-12 s, primera
     a 15 kills. Ya es el equivalente a Brawl/Arena de BOBA. Sumarle un contador de bajas
     visible en el HUD y un final claro (`outcome_victory`) es casi cosmetico y lo vuelve
     mucho mas jugable como calentamiento.
- En seleccion de campeon: BOBA tiene `lobby_kit_full` ("Full Kit") y `lobby_kit_basic`
  ("Preview"), una buena distincion para que nadie tenga que leer 4 habilidades si no quiere.
  Verificar que "Preview" muestre una descripcion corta y legible por campeon
  (`ChampionLocale` en `i18n`), y que la seleccion no revele al equipo enemigo lo que elegis
  antes de tiempo en modos con pick oculto.

**Prioridad**: Media (tutorial implicito + avisos contextuales); Baja para el resto.

---

## 3. Seleccion y lobby: menos incertidumbre, mas agencia

**Que hacen los grandes**: hacen que la seleccion sea predecible y justa; muestran informacion
util (cuantos ya eligieron, que queda disponible) y evitan castigos por azar.

**Evidencia**:
- *All Random, All Mid, Blind Bridge (2025)*: reemplazaron rerolls inconsistentes (5 a 15
  opciones segun como jugara el equipo) por Champion Cards (2 opciones seguras, lo no elegido
  va a la banca del equipo) porque la inconsistencia era frustrante y hacia que la gente no
  usara rerolls.
- *Dota "Tinkering With Turbo"*: mostrar cuantos jugadores eligieron cada heroe; el pick
  aleatorio no se revela al enemigo; sin ventajas por azar.

**Aplicacion a BOBA**:
- BOBA no tiene seleccion aleatoria obligatoria, pero el lobby si tiene reglas que afectan la
  experiencia: `host_champ_swap`, `host_team_swap`, `host_fill_bots`.
- Cuidar que estas opciones se entiendan en una linea en el lobby (ya tienen labels) y que
  `host_fill_bots` permita jugar 1v1, 2v2 o 3v3 completos sin esperar a 5 personas. El
  "LAN 3v3" necesita ser jugable con 2-3 humanos.
- Si se agrega un modo con seleccion aleatoria (por ejemplo, "ARAM puro" con campeones al
  azar en el futuro), seguir la leccion de LoL: dar siempre una opcion segura (2 cartas y
  banca de equipo) y no castigar/recompensar por el azar.

**Prioridad**: Baja/Media.

---

## 4. La comunidad y la comunicacion abierta como parte del onboarding

**Que hacen los grandes**: explican los cambios con el "por que", escuchan feedback y a veces
revierten; y cuando anuncian algo grande (mapa nuevo, modo nuevo), admiten que "las features
nuevas no van a importar si la partida no es buena".

**Evidencia**:
- *Dota "The New Frontiers Update is Here" (2023)*: junto con el mapa 40% mas grande,
  reconocen que las nuevas features no van a importar si la partida no es buena, y por eso
  acompanan con mejoras de matchmaking.
- *LoL State of Modes 2023*: aceptan que el cambio de ARAM fue positivo en encuestas pero
  que Tower Rubble no funciono, y prometen revertirlo; piden feedback explicito.
- *Leveling Up Bots (2023)*: comunican la data interna (Co-op vs AI no mejora winrate PvP)
  para justificar la inversion.

**Aplicacion a BOBA**:
- BOBA es un proyecto abierto y chico: mantener un `CHANGELOG` o notas de patch visibles en el
  repo (y si se publica, en la pantalla principal) con cambios de balance explicados en una
  linea. `docs/research` (este directorio) ya es una forma de documentar decisiones.
- No hace falta un sistema de analytics para iterar: los tests deterministas y las capturas
  `--screenshot` son la "data" base. Si en el futuro se mide algo, cuidar privacidad y
  simplicidad.

**Prioridad**: Baja.

---

## 5. Checklist de bots y onboarding

- [ ] Un jugador nuevo puede completar una partida 3v3 contra bots sin tocar la consola.
- [ ] Los bots usan los 4 hechizos de cada campeon de forma basica y comprensible.
- [ ] Los bots priorizan rol (frontline/ranged/support) sin scripts por campeon.
- [ ] Hay dificultad escalable (pensamiento, punteria, uso de reliquia, agresividad).
- [ ] El sandbox muestra ayuda de controles la primera vez.
- [ ] El HUD recuerda el error tipico (torreta sin oleada, reliquia lista, baja vida).
- [ ] `DEATHMATCH_3V3` se entiende como modo de practica y tiene marcador/final claros.
- [ ] El lobby permite jugar con pocos humanos + bots sin friccion.
- [ ] La IA no rompe determinismo ni presupuesto de tick (tests con bots activos).

---

## Fuentes

- Riot DashiJador, Riot Sentanel, `/dev: Leveling Up Bots` (2023-04-28):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-leveling-up-bots/>
- Riot, `/dev: Get Ready to Brawl` (2025-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-get-ready-to-brawl/>
- Riot, `/dev: Arena` (2023-06-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-arena/>
- Riot, `/dev: 2024 Split 3 Gameplay Changes` (2024-09-10):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2024-split-3-gameplay-changes/>
- Riot Yina, `/dev: League of Legends Classic` (2026-07-14):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-league-of-legends-classic/>
- Riot, `/dev: All Random, All Mid, Blind Bridge` (2025-06-09):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-all-random-all-mid-blind-bridge/>
- Riot Maxw3ll, `/dev: State of Modes 2023` (2023-02-16):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-state-of-modes-2023/>
- Valve, `Tinkering With Turbo` (2023-06-08):
  <https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5129083846337012326>
- Valve, `The New Frontiers Update is Here` (2023-04-20):
  <https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5133583099797056153>
- Valve, notas 7.36 (2024-05-23): <https://www.dota2.com/patches/7.36>
