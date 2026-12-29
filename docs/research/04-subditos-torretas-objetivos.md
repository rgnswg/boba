# 04 - Subditos, torretas y objetivos

BOBA ya tiene una base muy LoL-like: oleadas escalonadas, canon cada tercera oleada, super
subdito con inhibidor caido, torretas con prioridades, `Reinforced Armor` anti-backdoor y
cadena de invulnerabilidad de estructuras. Este documento junta lo que LoL y Dota 2 cambiaron
en estos sistemas y que vale la pena revisar en BOBA.

---

## 1. Empujar tiene que dar recompensas "por partes" (sin oro)

**Que hacen los grandes**: el empuje no debe ser un todo-o-nada (tirar la torreta entera). LoL
reparte la recompensa de empujar en placas y hace que las reglas de torreta sean simples y
legibles; Dota usa oleadas con mas presion y un boton de defensa con cargas.

**Evidencia**:
- *LoL 2026 Gameplay Preview (2025-12-01)*:
  - Placas de torreta **permanentes** y extendidas a torretas interiores y de inhibidor: "mas
    recompensas por partes para empujar". Antes las placas desaparecian por timer.
  - Se simplifican las reglas: en vez de "súbditos y campeones a distancia hacen 17% menos
    dano a las placas", **todas** las torretas reciben 20% mas de dano de campeones melee y
    tienen vida acorde. "Casi identico en practica, pero mas facil de entender y ahora aplica
    a mas que solo las torretas exteriores."
  - Las torretas interiores dejan de ganar resistencias pasados los 15 min; las exteriores no
    ganan tanto AD en mid/late.
  - **Homeguards** duran hasta llegar a la torreta exterior y, pasada la fase de carriles,
    hasta el súbdito mas avanzado de la linea (para reagrupar o volver a empujar mas rapido).
  - Mas oleadas en mid/late (cada 25 s y luego 20 s) con un melee/caster menos cuando hay canon
    para no inflar ingresos; **super súbditos en cada oleada** con inhibidor caido.
- *Dota 7.42 (2026)*:
  - **Glyph of Fortification** pasa a 2 cargas, recarga de 6 min, 7 s entre usos; deja de
    resetearse al caer edificios especificos. Menos defensa infinita, mas decision.
  - Los lane creeps se mueven hasta 25% mas lento si los sacan de su linea (no se puede
    secuestrar la oleada para siempre); las pulls cerca de la torreta T1 de safelane no cuentan.
  - Los siege creeps dejan de cambiar de aggro a las torretas que atacan heroes.
  - Bounties de edificios fijos y mas bajos (sin last-hit variable): el valor de empujar es
    predecible.
- *Dota 7.36 (2024)*: los creeps dominados ya no permiten saltarse la **Backdoor Protection**;
  el Glyph se refresca al caer el primer Melee Barracks en vez de la primera T3.

**Aplicacion a BOBA**:
- BOBA **no tiene oro ni items**, asi que una "placa" no puede pagar gold. Pero la idea de
  recompensa por partes se puede traducir a:
  1. **Feedback por umbrales de vida** de torreta (por ejemplo, al 66% y 33% se rompe una
     "placa" visual/auditiva y la torreta pierde un buff menor). Es casi cosmetico pero hace
     que empujar se sienta progresivo y ayuda a leer cuanto falta. Bajo costo.
  2. **Recompensa no economica** al romper la torreta exterior: por ejemplo, un breve buff de
     velocidad de movimiento para el equipo que la tira (tipo homeguards ofensivo) o revelar
     la reliquia por un tiempo. Cuidado: no debe snowballear de mas; si se implementa, que sea
     corto y que un test fijo el valor.
  3. Mantener las **reglas simples**: hoy torreta tiene prioridades (`Super -> Cannon -> Melee
     -> Caster -> Campeon`), `Reinforced Armor` (66.6% si no hay súbditos en rango), balas
     penetrantes (30% armadura) y heat. Son muchas reglas; conviene que el HUD/audio las
     comunique (ver [`05-claridad-legibilidad-feedback.md`](05-claridad-legibilidad-feedback.md)).
- **No agregar resistencias por tiempo** ni reglas especiales por tipo de torreta al estilo
  viejo de LoL; si algo no se puede explicar en una linea, probablemente sobra.
- **No agregar una glyph nueva** salvo que las partidas trabadas lo justifiquen (ver
  [`03-ritmo-comeback-snowball.md`](03-ritmo-comeback-snowball.md)).

**Prioridad**: Media.

---

## 2. Las oleadas necesitan identidad y comportamiento predecible

**Que hacen los grandes**: cada tipo de súbdito tiene un proposito claro; el jugador puede
predecir donde se va a encontrar la oleada y como va a favorecer a un bando; y el juego no
castiga al que intenta manipularla sin darle contrajuego.

**Evidencia**:
- *Dota 7.32 (2022)*: agrega el **Flagbearer Creep** (en cada segunda oleada, un melee es
  reemplazado por uno con 40% de resistencia magica y un aura) para darle "textura" a las
  oleadas.
- *Dota 7.41 (2026)*: ajusta el punto de encuentro de las oleadas de offlane/safelane
  desacelerando levemente los creeps de offlane y acelerando los de safelane hasta el 7:30,
  para corregir una asimetria de mapa.
- *Dota 7.42 (2026)*: cambios en composicion de oleadas tardias (menos melee tras el min 30,
  caster extra a los 35, siege cada 2.5 min) y slowdown de creeps sacados de linea.
- *LoL ARAM*: las oleadas son la unica fuente de presion contra torretas; los campeones de
  ARAM balanceados con ability haste/tenacity compensan que no hay jungla.

**Aplicacion a BOBA**:
- BOBA ya tiene: melee, caster, cannon (cada 3.ª oleada), super subdito (inhibidor caido),
  formacion en carril con slots laterales, stagger de 0.68 s, IA con stickiness, frustracion
  3 s, fuego distribuido y prioridad de frontline. Esta muy bien.
- Posibles mejoras derivadas de la evidencia:
  - **Rampa de oleadas tardias**: ver doc 03. Subir frecuencia sin subir cantidad por oleada.
  - **Super subdito todos los turnos** mientras el inhibidor este caido (ya pasa); evaluar
    que el super tenga bonus de dano a estructuras para que el inhibidor caido se sienta
    decisivo ("inhibidor = presion real", como dice LoL 2026).
  - **Previsibilidad**: que el canon salga siempre en el mismo slot y que el jugador pueda ver
    "proxima oleada en X s" en el HUD si se agrega el timer (bajo costo, buena claridad).
  - **Anti-secuestro de oleada**: en BOBA no se pueden "pull" oleadas como en Dota, pero los
    campeones con empuje (Mongo R, Pyra, etc.) pueden agrupar súbditos; si se detecta que un
    bando puede mantener una oleada trabada indefinidamente, aplicar una regla tipo Dota
    7.42 (los súbditos fuera de linea se mueven mas lento) es una solucion probada.

**Prioridad**: Media (rampa/timer), Baja (resto).

---

## 3. Objetivos: pacearlos, simplificar encuentros y no cansar

**Que hacen los grandes**: cuando los objetivos neutrales son demasiados o muy complejos, la
partida se vuelve una lista de tareas y no una pelea. Riot saco el segundo spawn de Void Grubs,
redujo su recompensa maxima y simplifico al Heraldo; Dota movio timers y recompensas de
Tormentor/Roshan varias veces entre 7.39 y 7.42 para encontrar el ritmo.

**Evidencia**:
- *LoL Season 2 Gameplay Preview (2025), Void Objective Pacing*: "los objetivos neutrales se
  volvieron demasiado demandantes... la frecuencia y el grado en que tenes que pensar en
  monstruos epicos es demasiado alta para un pacing sano". Removieron el segundo spawn de Void
  Grubs, retunearon recompensas para un maximo de 3 y adelantaron al Heraldo a los 15 min
  "para que los spawns esten mejor espaciados antes de los 20 min". Al Heraldo le sacaron una
  mecanica que hacia el encuentro lento ("Shelly's Gaze") y le subieron el dano para que sea
  "un encuentro mas simple y rapido, incluso en solo".
- *LoL Cat Cults, Rift Mechs and Baron's Revamp (2023)*: probaron estructurar la partida en tres
  fases con disparadores variables (early 0-14 min o 2 dragones; mid hasta el Heraldo o Baron a
  los 25). Las transiciones variables "estaban buenas", pero los disparadores necesitaban
  mucho trabajo; aprendieron que habia mucho margen de mejora en el flujo de objetivos
  alrededor del Baron.
- *Dota 7.39 / 7.40 / 7.41*: el spawn de Tormentor se movio de 15:00 a 20:00 y luego volvio a
  15:00 con ajustes de barrera/reflejo; se agrego **icono y timer de Tormentor** pingable en el
  minimapa; se limito el dano de Tormentor a no neutrales y se le dio 25% de resistencia a
  status. Objetivo: que el jugador entienda cuando y por que pelear por el.
- *Dota 7.38*: el rio con corriente da velocidad a favor y ningun castigo en contra; Roshan
  camina entre pits segun dia/noche y el minimapa muestra su estado ("vivo, muerto, o quizas
  vivo").

**Aplicacion a BOBA**:
- BOBA tiene **dos objetivos neutrales simples**: las reliquias de vida (15% HP/mana, 45 s).
  Eso es un lujo: no hay que sumar mas objetivos. La leccion de LoL es no convertir el juego
  en una agenda de timers.
- Lo que si se puede mejorar de las reliquias:
  - **Timer visible** de cuando vuelve la reliquia (como Tormentor/Roshan en Dota) en el
    minimapa o HUD. Hoy `HealthRelicState::cooldown` existe pero el jugador no tiene forma de
    saber si faltan 5 s o 40 s. Bajo costo, alto valor de claridad.
  - **Ubicacion intencional**: ya hay dos (centro y laterales). Si se agrega el bonus por
    desventaja del doc 03, que el objetivo siga siendo el mismo (no un monstruo nuevo).
  - **Encuentros simples**: nada de barreras ni reflejos de dano; la reliquia se toma al
    pisarla, como hoy.
- **Fases**: en BOBA las fases naturales son "torreta exterior en pie -> inhibidor -> nexo".
  Se puede hacer explicita la transicion (musica/audio/aviso) cuando cae la torreta exterior
  y cuando cae el inhibidor ("super subditos activos"), sin cambiar reglas.

**Prioridad**: Media para timer/aviso; Baja para sistemas nuevos.

---

## 4. Backdoor protection y reglas anti-atajo

**Que hacen los grandes**: protegen a la base de ataques sin oleada, pero con reglas claras y
sin agujeros.

**Evidencia**:
- *Dota 7.36*: creeps dominados ya no pueden saltarse la Backdoor Protection; el Glyph se
  refresca al caer el primer Melee Barracks.
- *Dota 7.42*: Fountain's True Sight 1200 -> 1800; la fuente de Dire se mueve ~300 unidades
  hacia su Ancient (defensa de base mas consistente y simetrica).
- *LoL 2026*: torretas de nexo reaparecen con **40%** de vida (no 100%) para evitar backdoors
  sin que matarlas sea una decision dudosa; antes, en 2025, reaparecian completas.

**Aplicacion a BOBA**:
- BOBA tiene `Reinforced Armor` (66.6% de reduccion si no hay minions enemigos en rango) y una
  cadena de invulnerabilidad estricta: eso ya cubre el anti-backdoor de torretas.
- Dos huecos/decisiones a revisar:
  - **Torretas de nexo sin reaparicion**: cubierto en el doc 03 (reaparicion parcial al 40%).
  - **Inhibidor**: hoy reaparece a los 90 s. Si se agrega reaparicion parcial de torretas de
    nexo, el timing del inhibidor y de las torretas de nexo debe ser coherente: un test fijo
    que si el inhibidor esta vivo, el nexo siga invulnerable (ya existe la regla).
- **Simetria**: las dos bases deben estar a la misma distancia del punto de encuentro de
  oleadas. BOBA es simetrico por construccion, pero conviene un test que compare distancias de
  spawn a torreta exterior y de torreta exterior a inhibidor.

**Prioridad**: Media.

---

## 5. Resumen de checks para BOBA

- [ ] Timer visible de reliquia en HUD/minimapa.
- [ ] Aviso de "inhibidor destruido: super subditos" y de "torreta exterior destruida".
- [ ] Test de simetria de distancias entre bases.
- [ ] Rampa de oleadas tardia con tope de unidades (medir presupuesto de tick).
- [ ] Evaluar reaparicion parcial (40%) de torretas de nexo.
- [ ] Evaluar umbrales visuales en torreta (placas) sin recompensa economica.
- [ ] Comunicar `Reinforced Armor` y heat de torreta de forma clara (VFX/HUD/audio).

---

## Fuentes

- Riot, `/dev: 2026 Season One Gameplay Preview` (2025-12-01):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2026-season-one-gameplay-preview/>
- Riot, `/dev: Season 2 Gameplay Changes Preview` (2025-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-season-2-gameplay-changes-preview/>
- Riot, `/dev: Cat Cults, Rift Mechs, and Baron's Revamp` (2023-11-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-cat-cults-rift-mechs-and-baron-s-revamp/>
- Valve, notas 7.42 (2026-11-18): <https://www.dota2.com/patches/7.42>
- Valve, notas 7.41 (2026-03-24): <https://www.dota2.com/patches/7.41>
- Valve, notas 7.39 (2025-05-29) y 7.40 (2025-12-16): <https://www.dota2.com/patches/7.39>,
  <https://www.dota2.com/patches/7.40>
- Valve, notas 7.38 (2025-02-19): <https://www.dota2.com/patches/7.38>
- Valve, notas 7.36 (2024-05-23): <https://www.dota2.com/patches/7.36>
- Valve, notas 7.32 (2022-08-23): <https://www.dota2.com/patches/7.32>
