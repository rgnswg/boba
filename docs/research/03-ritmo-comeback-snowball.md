# 03 - Ritmo, snowball, comeback y curacion

BOBA no tiene oro, items ni niveles: todo el "poder" de un equipo sale de sus campeones vivos y
de la posicion en el puente. Eso hace que las palancas clasicas de comeback (bounties, shutdown
gold, escalado de items) no existan, y que las palancas de **ritmo** (timers, oleadas,
estructuras, reliquias) importen el doble. Este documento junta lo que LoL y Dota 2 aprendieron
sobre no decidir una partida demasiado temprano y no dejarla estancada demasiado tarde.

---

## 1. Snowball sano: la ventaja temprana se premia, pero no decide la partida

**Que hacen los grandes**: quieren que dominar la fase temprana importe (si no, se juega
pasivo) pero que la ventaja tenga que **convertirse** en victoria a traves de conflictos
posteriores; y quieren compensar sin bajarle el poder al que va adelante.

**Evidencia**:
- *QGT 13.16 (2023)*: "un Darius que sale del carril con 3 kills y 40 cs arriba deberia poder
  ganar un 1v2 por su ventaja ganada, pero tiene que llevar esa ventaja a traves de exito
  repetido en un conflicto mas amplio de equipo antes de ganar la partida". Ademas: bajar el
  snowball en elite sin frenar el ritmo en pro; entre las ideas, "reducir el impacto de las
  muertes tempranas" y "bajar el impacto de las recompensas early de objetivos".
- *Season 2 Gameplay Preview (2025), Bounty Changes*: "los bounties de campeon deberian estar
  solo cuando claramente estan ayudando a que el equipo perdedor vuelva"; suprimieron bounties
  de campeon salvo que tu equipo este claramente ganando (medido por oro, experiencia y
  objetivos). El oro base por kill escala con el nivel del campeon (250 a 400 en vez de 300 fijo)
  para "pesar los pagos hacia el equipo perdedor sin hacer mas debiles a los que van
  snowballeando". Ejemplo: si estas 5/0 pero tu equipo pierde, no vales shutdown extra; asi el
  rival no "cobra" una recompensa garantizada por tu culpa.
- *Feats of Strength (2025)*: reemplazaron el oro directo de First Blood y First Turret por un
  sistema mejor-de-tres (First Blood, First Tower, tres objetivos epicos) cuyo premio es un
  buff de botas que **difiere y estructura** la ventaja, en vez de un chunk de oro volatil.

**Aplicacion a BOBA**:
- En BOBA el equivalente al "early lead" es matar campeones rivales y tumbar la torreta
  exterior. Hoy no existe ninguna recompensa de comeback ligada a eso: solo la reliquia de
  vida (15% HP/mana, 45 s). Si un equipo gana una pelea temprana y toma la reliquia, la
  ventaja se compone pero no hay contrapeso.
- **Proactive comeback, no pasivo**: la leccion de LoL es que el comeback debe premiar al que
  **hace algo** (matar al que esta fuerte, contestar un objetivo), no al que se esconde bajo
  la torreta. En BOBA las reliquias estan en el centro/laterales del puente: son objectives
  contestables. Una idea simple y de bajo costo:
  - Que la reliquia siga curando 15% fijo, pero que ademas acorte el tiempo de reaparicion
    pendiente del equipo que la toma cuando va perdiendo, o que otorgue un pequeno escudo.
  - Alternativa: que el **inhibidor destruido** (estar perdiendo) reduzca el respawn enemigo o
    aumente el valor de la reliquia para el equipo en desventaja. Cuidado con "premiar al
    perdedor sin esfuerzo": mejor que el bonus se aplique solo si el equipo en desventaja
    **captura** la reliquia.
- **No hacer mas debil al que va adelante** (leccion de bounties): evitar mecanicas que
  castiguen automaticamente al equipo que mata o que empuja; el comeback tiene que venir por
  decisiones de la partida, no por un impuesto invisible.
- **Timers de reaparicion**: la curva actual de BOBA (5 s hasta 3 min, +2 s/min, tope 30 s) es
  razonable. Conviene documentar en tests cuando conviene acelerarla (final de partida) para
  que las peleas decisivas no queden con 30 s de espera en un mapa tan corto.

**Prioridad**: Alta.

---

## 2. No dejar morir la partida en el final: evitar el "late-game sludge"

**Que hacen los grandes**: cuando detectan que las partidas se estancan en el final, no suman
mas poder tardio: **aceleran el cierre** subiendo la presion de los súbditos, bajando timers de
objetivos y reduciendo la defensa pasiva.

**Evidencia**:
- *Dota 7.42 (2026-11-18)*, presentado por prensa como "sacar a Dota del barro del late game":
  - El oro pasivo por minuto **ya no escala con el tiempo**; se reescalan los bounties de
    kills y se baja el bounty de edificios (sin last-hit variable por edificio).
  - **Glyph of Fortification**: deja de resetearse al caer edificios especificos, pasa a 2
    cargas con recarga de 6 min y 7 s entre usos (defensa menos infinita, mas decision).
  - Los lane creeps se mueven hasta 25% mas lento si los sacan de su linea (no se puede
    "guardar" la oleada indefinidamente).
  - **Roshan**: el tiempo de reaparicion baja 1 minuto por cada Roshan muerto hasta un minimo
    de 5 min (los objetivos finales se vuelven mas frecuentes).
  - **Tormentor**: empieza a dropear un consumible que invoca una oleada de **Mega creeps en
    cada linea** (presion directa a la base) y, desde la segunda muerte, un Aghanim's Shard.
  - Se reforma el spawn de oleadas (menos melee tras el min 30, un caster extra a los 35 min,
    siege mas frecuente) para que las oleadas tardias empujen mas sin inflar la economia.
- *LoL 2026 Gameplay Preview*:
  - Las **torretas de nexo reaparecen con 40% de vida** (en 2025 reaparecian con 100%): "lo
    bastante sanas para evitar backdoors, pero lo bastante debiles para que nunca te
    preguntes si convenia dejarlas vivas". Antes, con vida completa, a veces era mejor no
    matarlas.
  - Las **placas** de torreta ahora son permanentes y se agregan a torretas interiores y de
    inhibidor: "recompensas por partes" para empujar.
  - Los **súbditos aparecen mas seguido** pasado el early: cada 25 s (antes 30) y luego cada
    20 s, con un melee/caster menos cuando hay canon para no inflar ingresos. Los super
    súbditos aparecen **en cada oleada** con el inhibidor caido.
  - Se simplifican las reglas de torreta (melee hace 20% mas de dano, vida de torreta acorde;
    las interiores ya no ganan resistencias pasados los 15 min).
  - **Homeguards** duran hasta llegar a la torreta exterior y, pasada la fase de carriles,
    hasta el súbdito mas avanzado de la linea, para volver a la accion o reagrupar mas rapido.

**Aplicacion a BOBA**:
- BOBA ya tiene dos aceleradores de cierre: super súbditos cuando el inhibidor enemigo cae y
  el inhibidor es atacable tras la torreta exterior. Pero si el inhibidor **reaparece a los
  90 s** (constante `INHIBITOR_RESPAWN_DURATION`) y las oleadas son cada 22 s, una partida
  trabada puede quedar en un bucle de empujar y retroceder sin presion creciente.
- Ideas de bajo a medio costo, en orden:
  1. **Rampa de oleadas** (solo `rules.rs` + `step_minion_spawner`): que `wave_interval_secs`
     baje con el tiempo (por ejemplo 22 s -> 18 s -> 15 s a partir de los 8/14 min) y que el
     numero de súbditos por oleada no suba (para no romper el presupuesto de 60 unidades ni
     la sim). Test determinista de que el numero de entidades se mantiene bajo control.
  2. **Super súbditos mas amenazantes**: hoy sale un `MinionSuper` por oleada cuando el
     inhibidor rival esta caido. Se puede evaluar que, pasados X minutos con inhibidor caido,
     salga tambien el canon o que el super tenga mas dano a estructuras. Medir con test de
     tiempo de push.
  3. **Torretas de nexo con reaparicion parcial**: devuelve al equipo que defiende la
     posibilidad de salir de la base y evita el "backdoor seguro". Requiere tocar
     `update_structure_invulnerability` y la logica de respawn (`combat.rs`), y agregar un
     campo/timer en `Unit`/`World`. Empezar con un test que fije la regla: "torreta de nexo
     vuelve a los N s con 40% HP; si el inhibidor sigue caido, el nexo sigue vulnerable".
     Inspirarse en el aprendizaje de LoL 2025->2026: no al 100% (hace mal matarla), no al 0%
     (no ayuda a defender).
  4. **Glyph de BOBA**: un boton de equipo con 2 cargas y recarga larga que de invulnerabilidad
     breve a las estructuras del equipo. Es una mecanica nueva de input (hay que ver si encaja
     con el minimalismo de controles y con el servidor autoritativo). **Baja prioridad**;
     solo si las partidas trabadas siguen siendo un problema despues de (1)-(3).
- Evitar: ganar resistencias por tiempo (la leccion de LoL 2026 es al reves: simplificar) y
  agregar otro tipo de monstruo/objetivo sin datos que lo justifiquen.

**Prioridad**: Alta (rampa de oleadas), Media (torretas de nexo), Baja (glyph).

---

## 3. Objetivos que dan comeback sin oro (Dota 7.33 - New Frontiers)

**Que hacen los grandes**: cuando lanzaron el mapa 40% mas grande de Dota, agregaron objetivos
que **ayudan especialmente al que va atras**, pero que hay que ir a buscar y pelear:

- **Tormentor**: miniboss con barrera y reflejo de dano; al morir da Aghanim's Shard al
  heredero de **los dos heroes aliados con menos networth que aun no lo tengan**. Si todos ya
  lo tienen, da oro y XP a cada uno.
- **Wisdom Runes/Shrines**: XP para el equipo que las captura.
- **Lotus Pools**: recursos de vida y mana (no solo dano).
- **Watchers**: activar un punto de vision por 7 min, un objetivo de mapa que no da stats.
- **Twin Gates**: movilidad por el mapa, con canal de 3 s; crea puntos de encuentro.

**Evidencia**:
- *Dota 7.33 patch notes (2023-04-20)*, datafeed oficial; *Steam blog* "The New Frontiers Update
  is Here" (2023-04-20): "el mapa ahora es 40% mas grande" y "estas nuevas features no van a
  importar si la partida no es buena" (por eso anunciaron mejoras de matchmaking).
- *Dota 7.38 (2025-02-19)*: introduce corrientes en el rio (ir a favor de la corriente da
  hasta +150 de velocidad de movimiento, ir en contra **sin penalidad**); el estado de Roshan
  en el minimapa muestra "vivo, muerto, o quizas vivo" con un timer hasta el respawn
  garantizado. La direccion del rio favorece rotaciones rapidas sin castigar al que la remonta.

**Aplicacion a BOBA**:
- BOBA ya tiene su version del "objetivo neutral": las **reliquias de vida** en el centro y
  laterales del puente. Lo interesante de Dota es que el objetivo **favorezca al que va
  atras sin darle nada al que ya gana en exceso**. Se puede implementar con una regla simple
  y testeable en `step_health_relics`:
  - Si el equipo que toma la reliquia tiene menos estructuras en pie (o menos campeones
    vivos), la curacion pasa de 15% a, por ejemplo, 22% + un escudo breve; si esta parejo o
    adelante, se mantiene en 15%.
  - Debe ser **proactivo**: el bonus solo aplica al capturar la reliquia, no por estar atras.
- **Sinergia con la vision**: los Watchers son un recordatorio de que la vision tambien es un
  objetivo. BOBA tiene arbustos y True Sight de torreta; no hace falta un sistema nuevo, pero
  si la reliquia central esta en zona de arbusto, controlar el arbusto es parte de la pelea.
- **Currents**: la idea de "moverse a favor del flujo es gratis, en contra no castiga" es una
  buena vara para mecanicas de mapa: los pasillos del puente no deberian volverse trampas.

**Prioridad**: Alta para el bonus de reliquia por desventaja; Baja para el resto.

---

## 4. Curacion: permitirla, pero con counterplay y costo de oportunidad

**Que hacen los grandes**: la curacion es satisfactoria para quien la usa y frustrante para
quien la recibe. La curacion sostenida que supera el dano ("drain tanking") elimina la razon
para pelear y no se debe permitir sin counterplay; la cura aceptable depende tanto del diseno
sano como de la **percepcion de justicia** del rival.

**Evidencia**:
- *QGT 7/29 (2022), filosofia de curacion*:
  - "Curar sostenido, burst heal... reduce la calidad del gameplay porque crea un incentivo a
    no pelear".
  - Separan **Core Healers** (su identidad es curar: Soraka, Mundo, Aatrox) de **Incidental
    Healers** (curan de yapa: Nami, Ahri, Irelia). Si un incidental puede tanquear curando, la
    curacion se paso de rosca.
  - El counterplay va por el kit, no solo por comprar antiheal: "encontrar flancos es facil
    contra Soraka por su CC con delay y su baja velocidad base"; Red Kayn es kiteable y
    dependiente de acertar hechizos.
  - Grievous Wounds (antiheal) es una salida para evitar que apilar curas sea invencible, pero
    "no esperes que comprar GW te haga ganar contra un heavy healer" (igual que comprar
    armadura contra Zed no te garantiza sobrevivir a su burst).
- *Dota 7.39 / 7.41 (2025-2026)*: unificaron lifesteal, spell lifesteal y regeneracion bajo
  un stat "Health Restoration" con topes (-100% a +100%) para que las interacciones de curacion
  no se multipliquen sin control; 7.41 hizo que la reduccion de heal entrante y la
  amplificacion de heal saliente dejen de apilarse aditivamente.
- *Milio (2023)*: enchanter accesible pero con debilidades: resistencias y HP bajos, rangos mas
  cortos, y **si gasta hechizos en si mismo, su equipo no recibe buffs**.

**Aplicacion a BOBA**:
- Las reliquias curan 15% de HP y maná: escalan con `max_hp`/`max_mana`, que en BOBA dependen
  solo del campeon (no hay items), asi que no hay riesgo de "curar mas que el dano" salvaje.
  El cooldown de 45 s y las dos ubicaciones fijas ya obligan a exponerse.
- **Sorora** (support enchanter, pendiente) es el caso de riesgo: en 3v3 hay menos fuentes de
  burst que en 5v5 y una heal sostenida puede volver a un equipo literalmente inmortal.
  Lineamientos que surgen de la evidencia:
  - Sus curas deben costar mana alto o tener cast time/canal corto y rango menor al de un
    mago (como Milio), para que curar sea una decision y no un boton automatico.
  - Debe tener counterplay inherente: skillshots con delay, zona de la que se puede salir, o
    curas que requieren mantener linea de vision cerca del aliado.
  - Si el kit incluye cura en porcentaje de vida maxima, poner un tope por segundo ("no drain
    tanking") y evaluar un debuff de antiheal en algun kit (Jester/Pyra/Berso) solo si los
    tests muestran que una composicion de doble healer no se puede matar.
  - Test determinista: "Sorora + frontline aguanta N segundos de dano de 3 campeones sin
    morir" con un numero objetivo, para hacer visible el problema.
- En el cliente/UX: que la curacion y el escudo tengan feedback claro (ya existen popups y
  audio); la percepcion de justicia del rival depende de ver cuanto se curo y por que.

**Prioridad**: Alta para el diseno de Sorora; Media para reglas de reliquia.

---

## 5. Modo rapido (Turbo): comprimir timers, no romper reglas

**Que hacen los grandes**: para sus modos rapidos, Valve adelanta la disponibilidad de
recursos y acelera los objetivos, en vez de reescribir las reglas del juego. Tambien cuida la
informacion en la seleccion: mostrar cuantos jugadores eligieron cada heroe, no revelar al
enemigo la seleccion aleatoria, y quitar privilegios que distorsionan (mango gratis por pick
aleatorio).

**Evidencia**:
- *Dota "Tinkering With Turbo" (2023-06-08)*: Wisdom Rune XP +100%, Lotus spawn de 3 min a
  90 s, Aghanim's Shard disponible 9:45 -> 7:30, Infused Raindrop 3:30 -> 1:30; interfaz de
  seleccion mostrando cuantos jugadores ya eligieron; se removio la restriccion de pick
  aleatorio en los ultimos 10 s. El lema del articulo: "More Fast, Less Furious".

**Aplicacion a BOBA**:
- `URF_3V3` de BOBA hoy solo cambia `cooldown_mult = 0.25`. Para que se sienta "Turbo" y no
  solo "caos", se podrian comprimir tambien:
  - `wave_first_spawn_secs` y `wave_interval_secs` (por ejemplo oleadas mas rapidas);
  - `respawn_base_secs`/`respawn_max_secs` mas bajos;
  - recarga de reliquias mas corta (necesitaria mover `45.0` de `HealthRelicState` a
    `MatchRules` o a un multiplicador).
- Cuidado: cambiar `wave_interval_secs` a la mitad duplica la cantidad de oleadas simultaneas
  si los súbditos no mueren; con el presupuesto de tick de 60 unidades hay que testear el
  peor caso. Mejor bajar `cooldown_mult` y timers de respawn/reliquia que duplicar oleadas.
- Los modos rapidos son un excelente lugar para experimentar sin ensuciar `ARAM_3V3`.

**Prioridad**: Baja/Media (variante).

---

## Fuentes

- Riot Phroxzon, `Quick Gameplay Thoughts: 13.16` (2023-08-25):
  <https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-13-16/>
- Riot, `/dev: Season 2 Gameplay Changes Preview` (2025-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-season-2-gameplay-changes-preview/>
- Riot, `/dev: 2025 Season One Gameplay Preview` (2024-11-25):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2025-season-one-gameplay-preview/>
- Riot, `/dev: 2026 Season One Gameplay Preview` (2025-12-01):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2026-season-one-gameplay-preview/>
- Riot Phroxzon, `Quick Gameplay Thoughts: 7/29` (2022-07-29):
  <https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-7-29/>
- Valve, `7.42 Gameplay Update` / notas 7.42 (2026-11-18):
  <https://www.dota2.com/patches/7.42> y
  <https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1849827110425804>
- Valve, notas 7.33 "New Frontiers" (2023-04-20): <https://www.dota2.com/patches/7.33>
  (blog: <https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5133583099797056153>)
- Valve, notas 7.38 "Wandering Waters" (2025-02-19): <https://www.dota2.com/patches/7.38>
  (blog: <https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1792116353143320>)
- Valve, notas 7.41 (2026-03-24): <https://www.dota2.com/patches/7.41>
- Valve, `Tinkering With Turbo` (2023-06-08):
  <https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5129083846337012326>
- Riot Phlox, `/dev: Augmentmaxxing ARAM: Mayhem` (2026-05-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-augmentmaxxing-aram-mayhem/>
- Riot, `Designing Milio: Friends and Flames` (2023-03-20):
  <https://www.leagueoflegends.com/en-us/news/dev/designing-milio-friends-and-flames/>
