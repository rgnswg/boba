# 01 - Combate, ritmo y diseno de kits

Hallazgos sobre tiempo para matar (TTK), legibilidad de la pelea, presupuesto de poder y como
Riot disena, revisa y rehace campeones. Es el bloque mas directamente aplicable a BOBA porque
el juego no tiene economia: **todo el combate es kit + posicionamiento**.

---

## 1. El ritmo de combate manda sobre la percepcion de calidad

**Que hacen los grandes**: cuando el combate se acelera demasiado, las acciones dejan de ser
legibles y el jugador siente que gana el reflejo y no la habilidad. Riot llego a la conclusion
de que frenar el dano mejoro la percepcion de calidad del juego **sin tocar el matchmaking**.

**Evidencia**:
- *LoL Split 3 2024*: nerfearon 5-15% de eficiencia de stats a casi todos los items legendarios
  para "frenar el ritmo de combate, reducir snowballing y que el campeon ocupe mas del
  presupuesto de poder". Su justificacion: los jugadores mejoraron mucho farmeando, la
  economia acelero y los items dan mas dano que durabilidad. Citan que tras el Durability
  Update los jugadores reportaron mejoras grandes en la percepcion de calidad de las partidas
  "sin haber tocado el matchmaking": al frenar el combate, las acciones fueron mas legibles y
  el kit completo importo mas que los reflejos.
- *QGT 13.16*: tras el parche de durabilidad 12.10, los asesinos y burst no eran viables; el
  objetivo fue volver al 12.12 (mas o menos 10% mas durable que 12.9 para campeones fragiles).
  Phroxzon senala que el dano "se filtra hacia arriba" con el tiempo por nerfs a items de
  durabilidad y porque los jugadores prefieren buffs de dano.
- *LoL Classic (2026)*: "en Classic los campeones tienen fortalezas y debilidades mas
  marcadas, los misiles y dashes son mas lentos y hay mas stuns... cada hechizo cuesta mas y
  hace bastante mas dano; tenes que ser mas estrategico".

**Aplicacion a BOBA**:
- BOBA ya juega de forma "Classic" en varios sentidos: sin items que escalen el dano, sin
  niveles y con 10 kits acotados. La palanca de ritmo es directamente **numerica** (cooldowns,
  velocidades de proyectil, windup de autoataque, radios, duraciones de CC).
- Cada vez que se agregue o retoque un kit, conviene medir el **TTK de teamfight** con tests
  deterministas en `world/tests.rs`: si un combo sin respuesta mata en menos que el windup de
  un basico rival, probablemente no hay ventana de reaccion.
- Ventaja de BOBA: la sim a 60 Hz y el `FIXED_DT` permiten hacer tests de time-to-kill
  deterministas que en LoL son imposibles de reproducir.
- Cuidado con sistemas que aceleren el ritmo sin control (por ejemplo, `URF_3V3` con
  `cooldown_mult = 0.25`): es una variante divertida, pero como modo por defecto degradaria la
  legibilidad de la pelea. Medir URF como modo "caos" y no como balance base.

**Prioridad**: Alta (es el criterio que deberia guiar cualquier cambio de numeros).

---

## 2. Presupuesto de poder: campeon > sistema, y cada clase con identidad

**Que hacen los grandes**: definen explicatamente donde viven las fortalezas de cada arquetipo
y evitan que un sistema externo eclipse al kit.

**Evidencia**:
- *Split 3 2024*: el objetivo de nerfear items fue que "los campeones ocupen una porcion mas
  grande del presupuesto de poder"; nadie entra a jugar "para jugar Infinity Edge", entra a
  jugar Jinx o Yasuo. Ademas separaron mas los items de skirmisher, diver y juggernaut (20%,
  ~50% del presupuesto en defensa respectivamente) para que las clases se sintieran distintas.
- *ARAM: Mayhem (2026)*: cuando los Traits otorgaban tanto poder, **tapaban al campeon**; la
  gente elegia por el efecto del Trait y no por aumentar su campeon. Los sacaron y pasaron a
  "augments que empoderan la fantasia del campeon" (Ability Augments y Quest Augments).

**Aplicacion a BOBA**:
- Ya se cumple por construccion: no hay items ni niveles; el power budget es el kit.
- **Regla para nuevos campeones** (Sorora, Pat'hovic): que la identidad mecanica del kit sea
  legible en 1 frase y no dependa de una regla oculta. Si un hechizo existe solo para "dar
  stats", probablemente esta de mas.
- Si en el futuro se agregan variantes tipo "augments" o bendiciones, que sea un modo
  **separado** via `MatchRules` (y que no compita con el kit en el ARAM base).

**Prioridad**: Media (checklist de diseno).

---

## 3. Counterplay, riesgo y recompensa: Briar, Yuumi, Mel

**Que hacen los grandes**: las mecanicas nuevas y "divertidas" son aceptables solo si el rival
tiene una forma clara de jugar contra ellas; si no, se vuelven frustrantes y se rehacen aunque
sean populares.

**Evidencia**:
- *Yuumi rework (2023)*: uno de los objetivos explicitos fue "apoyar la untargetability a
  largo plazo creando otras vias de counterplay" y "limitar su presencia en Pro limitando
  outputs de optimizacion menos obvios". Tambien buscaban una experiencia positiva para
  jugadores nuevos.
- *Mel Midscope (2026)*: el [W] reflejar hechizos era una mecanica de alto riesgo. La
  midieron: tras el pico inicial de bans quedo en ~30-15% ban, 48-49% winrate y >10% pick; un
  ano despues estaba en 45-47% winrate y menos de la mitad de pick, con los pro
  explotandola. Conclusion: no se podia balancear sin que la frustracion del rival se
  desbordara. Probaron versiones (rango mas corto; robar el primer misil) y las dos fallaron:
  la segunda era "caos total en pelea porque no estaba claro que hechizo bloqueaste primero".
  Terminaron quitando el reflejo y dejando destruir + contraatacar, que es mas claro y mejor
  para proteger aliados.
- *Briar (2023)*: el concepto es una assassina que, al entrar en frenesi, **pierde el control**
  (se auto-provoca); el riesgo es parte del contrato del kit, no una penalizacion escondida.
- *QGT 13.4*: distingue **agencia** (que tus decisiones muevan el resultado) de **poder** (que
  tus numeros sean grandes). Un ADC alimentado puede tener mucho poder y poca agencia si el
  jungla decide quien se alimenta.

**Aplicacion a BOBA**:
- Revisar kits actuales con la pregunta de Mel: "si un rival juega perfecto, puede hacer algo
  contra esto que sea legible?".
  - `jester.rs`: clon/destello y sigilo son mecanicas de informacion; asegurar que el rival
    tenga cues (sonido, VFX, aparece en minimapa cuando corresponde) y que no existan
    reflect/steal de hechizos que dependan de saber que projectile llego primero.
  - `rick.rs`: portal hipnotico con slow; el control de zona debe tener borde visible y
    duracion clara.
  - `catcho.rs`: gancho + taunt; el counterplay es esquivar el gancho, pero si el taunt es
    inevitable tras el gancho, el tiempo total de CC debe dejar ventana de respuesta al equipo.
- Para **Sorora** (support): su poder no puede ser "curar infinito desde atras sin riesgo";
  ver la seccion de curacion en [`03-ritmo-comeback-snowball.md`](03-ritmo-comeback-snowball.md).
- Para **Pat'hovic** (juggernaut): el aguante debe venir con una debilidad clara (rango,
  movilidad, dependencia de golpear) como Walldo o Mongo; no solo "mas HP".

**Prioridad**: Alta para kits nuevos; Media para auditoria de los existentes.

---

## 4. Facil de aprender, dificil de dominar (Milio)

**Que hacen los grandes**: cada habilidad tiene una ejecucion confiable (fallback) y la
maestria viene de optimizar, no de no equivocarse. Las debilidades se disenan a proposito y se
comunican con el rango y los stats.

**Evidencia**:
- *Designing Milio (2023)*:
  - Q confiable a corta distancia y con auto-target usando minions; W "set it and forget it" y
    recasteable; E con dos cargas; R cura, limpia y da tenacidad "asi que mientras lo use en
    combate es probable que tenga algun resultado exitoso".
  - Debilidades intencionales: es esquivable pero si le llegan es facil de ejecutar; sus
    resistencias y HP son bajos; **si gasta hechizos para salvarse, su equipo no recibe
    buffs** (costo de oportunidad); sus rangos son apenas mas cortos que los de un enchanter
    tipico para obligarlo a acercarse.

**Aplicacion a BOBA**:
- Checklist para kits nuevos:
  1. Cada habilidad tiene un uso basico confiable (no requiere combo de 3 teclas para no ser
     inutil).
  2. El techo de maestria esta en el orden, timing, apuntado y uso de recursos (energia/mana).
  3. Las debilidades son mecanicas y visibles (rango, windup, costo, enfriamiento), no numeros
     escondidos.
  4. Hay costo de oportunidad: usar una habilidad para sobrevivir significa resignar presion.
- Los 3 kits ya implementados con "recast" (`mongo` Q1/Q2, `kitena`, etc.) siguen esta linea;
  Sorora deberia tener un W/E recasteable o con cargas para perdonar errores.

**Prioridad**: Media.

---

## 5. Midscope: como se decide y ejecuta un rework

**Que hacen los grandes**: usan datos (pick rate, win rate, ban rate, abandono de mains) mas
"pasion" del equipo para elegir objetivos, y un proceso de cuatro fases con playtests diarios.

**Evidencia**:
- *The Midscope Process & Rell (2023)*: cuatro fases: (1) encontrar la oportunidad (datos +
  alguien del equipo que diga "este campeon no cumple su fantasia"); (2) exploracion y
  bloqueo de kit (ideas en papel, las mejores al juego, **al menos dos playtests por dia**);
  (3) planificacion y coordinacion con arte y Gameplay Analysis; (4) iteracion, refinamiento y
  pulido. El "North Star" es que el campeon vuelva a cumplir su fantasia.
- *Mel Midscope (2026)*: es un caso real de midscope fallido que termino en cirugia mayor:
  probar, medir con datos reales, admitir que una mecanica no se puede balancear y quitarla.

**Aplicacion a BOBA**:
- Con 10 campeones y tests deterministas en `boba-sim`, el equivalente a "playtest 2 veces por
  dia" es barato: tests de combos, TTK y edge cases en `world/tests.rs` corren en milisegundos.
- Documentar cada rework en `docs/champions/*.md` (como ya se hace) y registrar que se probo y
  se descarto (por ejemplo, "recast invalido se limpia con `prune_invalid_recasts`").
- Si un kit no se puede balancear sin frustracion (ver Mel), la salida correcta es simplificar
  la mecanica, no taparla con numeros.

**Prioridad**: Baja/Media (proceso).

---

## 6. Lo que NO conviene copiar

- **Cantidad de mecanicas**: Mel W intentaba robar el primer misil; el costo de conocimiento
  era enorme ("Mel players tenian que saber lanzar todo hechizo de proyectil del juego").
  BOBA tiene 10 campeones y un roster acotado: no lo cambien por un sistema de augments o
  variantes que multiplique reglas por partida.
- **Movilidad y dashes en exceso**: LoL Classic vuelve atras justamente en movilidad y
  velocidad de misiles; BOBA ya tiene kits moviles (Mongo). No hace falta escalar mas.
- **"Poder" sin agencia** (QGT 13.4): un campeon con numeros altos que depende de que el equipo
  le cree la situacion puede sentirse frustrante en solo queue. En 3v3 con bots (F2) y
  jugadores nuevos, la agencia individual importa aun mas.

---

## Fuentes

- Riot, `/dev: League of Legends Classic` (2026-07-14):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-league-of-legends-classic/>
- Riot, `/dev: 2024 Split 3 Gameplay Changes` (2024-09-10):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2024-split-3-gameplay-changes/>
- Riot Phroxzon, `Quick Gameplay Thoughts: 13.16` (2023-08-25):
  <https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-13-16/>
- Riot Axes, `Quick Gameplay Thoughts: 13.4` (2023-02-24):
  <https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-13-4/>
- Riot, `Designing Milio: Friends and Flames` (2023-03-20):
  <https://www.leagueoflegends.com/en-us/news/dev/designing-milio-friends-and-flames/>
- Riot, `Champion Insights: Briar` (2023-08-30):
  <https://www.leagueoflegends.com/en-us/news/dev/champion-insights-briar/>
- Riot, `/dev: Launching Yuumi's Rework` (2023-03-10):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-launching-yuumi-s-rework/>
- Riot, `/dev: Mel Midscope` (2026-10-20):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-mel-midscope/>
- Riot Yasuna / Riot Raptor, `/dev: The Midscope Process & Rell` (2023-03-17):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-the-midscope-process-rell/>
- Riot Phlox, `/dev: Augmentmaxxing ARAM: Mayhem` (2026-05-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-augmentmaxxing-aram-mayhem/>
