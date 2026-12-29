# 07 - Proceso, iteracion y lecciones (que salio mal y que se revirtio)

Los documentos anteriores miran sistemas concretos. Este mira **como trabajan** Riot y Valve:
prototipar barato, medir, aceptar que una idea no funciona y revertirla. Para BOBA, un
proyecto chico con tests deterministas, estas practicas valen tanto como cualquier mecanica.

---

## 1. Prototipar feo y rapido, con un objetivo claro

**Que hacen los grandes**: prueban ideas con prototipos minimos y fechas cortas, y no las
lanzan hasta que la fantasia basica funciona.

**Evidencia**:
- *Bringing Mayhem to ARAM (2025)*: el prototipo inicial de ARAM: Mayhem lo hicieron **un
  ingeniero y un disenador en dos dias**: agarrar los augments de Arena y meterlos en ARAM.
  "Para nuestra sorpresa, el prototipo fue emocionante desde el primer momento." Despues
  vinieron meses de pulido de legibilidad y balance.
- *Get Ready to Brawl (2025)*: Brawl nacio en **Thunderdome**, un game jam interno de una
  semana. De ahi tambien salieron la **herramienta de practica multijugador** y los
  **indicadores de rango de torreta**, dos features que son justamente QoL/claridad.
- *Arena (2023)*: los primeros prototipos usaban pedazos de mapas de modos viejos; al ver que
  2v2 necesitaba espacios propios, construyeron cuatro arenas a medida con mecanicas nuevas
  (Deep Water, Power Flower).

**Aplicacion a BOBA**:
- `MatchRules` en `boba-sim/src/rules.rs` es un excelente mecanismo de "feature flags": un
  modo experimental (Brawl 3v3, ARAM Mayhem de BOBA, URF con timers comprimidos) puede vivir
  como `const` sin tocar `ARAM_3V3`.
- El costo de prototipar en BOBA es bajisimo comparado con LoL: no hay arte externo, no hay
  red compleja, los tests corren en milisegundos y el cliente se valida con `--screenshot`.
  Un prototipo de mecanica nueva deberia poder medirse en una tarde.
- Usar el espiritu de Thunderdome para QoL barato: los **indicadores de rango de torreta** de
  LoL nacieron de un prototipo de una semana y son oro puro de claridad. En BOBA, timers de
  reliquia, avisos de oleada o un indicador de heat de torreta son candidatos ideales.

**Prioridad**: Alta como forma de trabajo.

---

## 2. Aceptar el veredicto y revertir sin drama

**Que hacen los grandes**: cuando una mecanica no se puede balancear o no se disfruta, la
quitan, aunque tenga tiempo invertido. No la tapan con numeros.

**Evidencia**:
- *ARAM Tower Rubble (State of Modes 2023)*: el update de ARAM en su conjunto fue muy bien
  recibido en encuestas, pero el rubble fue impopular: "cambio el foco del combate a los
  choke points y la vision, lejos del push-and-pull de teamfighting que la gente juega ARAM".
  Riot lo redujo fuertemente o lo revirtio.
- *ARAM: Mayhem 2026*: el sistema de **Traits** homogeneizaba builds y partidas, tapaba a los
  campeones y dejaba flojos a los augments individuales; lo sacaron.
- *Mel Midscope (2026)*: el [W] de reflejar hechizos no se podia balancear sin frustracion;
  probaron dos variantes y las dos fallaron; lo reemplazaron por destruir el proyectil y
  contraatacar, mas claro y mejor para proteger aliados.
- *Dota 7.41 (2026)*: **Facets** (introducidas en 7.36, mayo 2024) fueron removidas del juego
  poco menos de dos anos despues; las habilidades innatas dejaron de escalar con el nivel de
  otras habilidades y pasaron a bonos fijos o "por nivel". Valve no tuvo problema en desarmar
  una feature de personalizacion enorme.
- *Dota 7.42 (2026)*: el Glyph de Fortificacion deja de resetearse al caer edificios y pasa a
  2 cargas con recarga de 6 min; el respawn de Roshan baja con cada muerte; el oro pasivo deja
  de escalar con el tiempo. Son correcciones de diseno que habian generado partidas
  estancadas o snowball desmedido.

**Aplicacion a BOBA**:
- Llevar un registro simple de decisiones y reversiones: que se probo, por que, y que test lo
  cubre. Puede vivir en `docs/champions/*.md` para kits y en este directorio para sistemas.
- Si un campeon o una regla necesita "parches sobre parches" para ser viable (por ejemplo,
  tres buffs de dano seguidos o un caso especial en el sim), la senal es de rediseno, no de
  numero. La leccion de Mel/ARAM Mayhem es explicita: simplificar antes que esconder.
- Con tests deterministas se puede hacer "ingenieria de reversion" barata: un test que
  documente el comportamiento actual (por ejemplo, "con inhibidor caido sale 1 super subdito
  por oleada") permite cambiarlo y volver atras con confianza.

**Prioridad**: Alta (cultura de trabajo).

---

## 3. El balance es un medio, no un fin

**Que hacen los grandes**: definen que experiencias quieren habilitar (diversidad de campeones,
composiciones viables, partidas divertidas) y usan el balance como herramienta, con topes y
principios de justicia. No persiguen un 50% de winrate perfecto a costa de diversidad.

**Evidencia**:
- *Augmentmaxxing ARAM: Mayhem (2026)*: "el balance y el tuning son un medio para una
  experiencia divertida, no un estado estricto que mantener". Reglas que citan: cada campeon
  deberia tener una build fuerte para buscar; ninguno deberia lograrla siempre; la build no
  deberia ser el unico determinante de la victoria.
- *State of Modes 2023*: en ARAM balancean campeones con stats secundarios (tenacity, ability
  haste) y quieren poner **limites a cuanto se puede mover cada palanca**, porque moverse
  demasiado en una direccion degrada la experiencia de un campeon.
- *QGT 13.16 y 13.4*: distinguen **poder** (numeros) de **agencia** (que tus decisiones
  muevan el resultado). Un campeon puede ser fuerte y sentirse mal si no tiene agencia; al
  reves, uno debil con mucha agencia puede ser divertido.
- *QGT 7/29*: la percepcion del rival importa: una curacion puede ser justa y aun asi
  frustrante si no se entiende o no tiene counterplay claro.

**Aplicacion a BOBA**:
- BOBA no tiene winrate por campeon medido en produccion: el balance se valida en tests y
  playtests locales. Aun asi, conviene fijar de antemano que se quiere:
  - todos los campeones deberian ser elegibles en 3v3 (no solo los que hacen mas dano);
  - ninguna composicion deberia ganar por "no morir" (doble heal/tanque) sin interaccion;
  - la agencia del jugador en 3v3 es critica: cada campeon deberia poder hacer algo relevante
    aunque su equipo vaya perdiendo (oleada, reliquia, torreta, zona).
- Los tests de `boba-sim` pueden convertir estos principios en **invariantes**: por ejemplo,
  "ningun campeon puede sanar mas del X% de su vida por segundo en un 1v1", "el tiempo medio
  de push de una oleada con inhibidor caido es menor a N segundos", "URF no supera 60
  unidades activas".
- Poner topes explicitos a los parches numericos: si un campeon necesita >15-20% de ajuste
  para ser viable, revisar el kit.

**Prioridad**: Media.

---

## 4. Iterar seguido y con foco: parches chicos, temporadas con foco

**Que hacen los grandes**: lanzan parches con frecuencia y con focos explicitos; cuando un
tema aparece en feedback (por ejemplo, Turbo "more fast, less furious"), agrupan cambios
alrededor de ese foco.

**Evidencia**:
- *Dota 7.41*: entre la 7.41 y la 7.42 hubo **7.41a, b, c, d, e, f** en pocos meses, mas 7.42a
  a los 6 dias de la 7.42. El versionado permite corregir rapido sin esperar una temporada.
- *Dota "Tinkering With Turbo" (2023)*: los cambios de Turbo se presentan como una iniciativa
  ("More Fast, Less Furious") con lista concreta: Wisdom Rune +100% XP, Lotus de 3 min a 90 s,
  Shard 9:45 -> 7:30, Raindrop 3:30 -> 1:30, UI de seleccion con conteo de picks, sin
  ventajas al pick aleatorio.
- *LoL: Arena Round Three (2024), Grand Reckoning (2025), Leveling Up Arena (2026)*: Arena
  evoluciona con eventos, QoL y ajustes por temporada, sin cambiar el modo base.
- *LoL 2024 Split 3*: un parche con foco unico ("Champion Emphasis, Combat Pacing, and
  Snowballing") con varias palancas alineadas (items, durabilidad, composicion de equipo).

**Aplicacion a BOBA**:
- Adoptar un patron de "version + foco": por ejemplo `0.x` de balance de campeones, `0.y` de
  ritmo de partida (oleadas, respawn, reliquias), `0.z` de QoL/claridad. Sin necesidad de
  infraestructura: un `CHANGELOG.md` y un tag de git alcanzan.
- Cada patch deberia tener **pocas palancas relacionadas**; si se tocan dano, timers y mapa a
  la vez, no se sabe que causo el efecto. Los tests deterministas ayudan a aislar.
- `docs/champions/ROSTER.md` ya marca que campeones estan implementados y pendientes (Sorora
  y Pat'hovic estan solo con rig y stats). Ese es el foco natural del proximo ciclo: terminar
  kits pendientes con el checklist de `01-combate-pacing-y-kits.md` y `03-...` antes de
  agregar sistemas nuevos.

**Prioridad**: Baja/Media (proceso).

---

## 5. Que NO conviene copiar de estos juegos

- **Sistemas de personalizacion gigantes**: Facets, augments persistentes, runas, items.
  Funcionan en juegos con equipos de diseno enormes; en BOBA agregarian costo de lectura y
  de mantencion sin resolver un problema real. La leccion de LoL 2024/ARAM Mayhem es que el
  poder debe estar en el campeon.
- **Perseguir el 50% de winrate a toda costa**: con 10 campeones y 3v3, un ajuste de numeros
  por temporada no justifica complejidad nueva.
- **Copiar la solucion sin el problema**: la reaparicion de torretas de nexo al 40% o el Glyph
  de Dota responden a problemas de partidas de 30-40 min con economia. En BOBA hay que medir
  primero si el problema existe (tests de duracion de partida / push) antes de importar la
  solucion.
- **Convertir cada queja en parche**: Riot espera data y patrones antes de tocar. Con tests
  deterministicos es facil ver si un caso es real o una anecdota.

---

## 6. Checklist de proceso para BOBA

- [ ] Cada idea nueva arranca como `MatchRules` experimental o flag, no en el preset base.
- [ ] Cada cambio de gameplay tiene al menos un test determinista nuevo o actualizado.
- [ ] Los cambios de VFX/UI se verifican con `--screenshot`.
- [ ] Un `CHANGELOG.md` con "que cambio y por que" por version.
- [ ] Revisar periodicamente que el codigo no acumule casos especiales de balance; si aparecen
  tres reglas para el mismo problema, redisenar.
- [ ] No agregar un sistema nuevo antes de completar los kits pendientes y de cerrar los
  huecos de claridad baratos (timers, anuncios, feedback de torreta).
- [ ] Documentar reversiones: que se probo, por que se saco, que test lo cubre.

---

## Fuentes

- Riot Mindoori, Riot Rioul, Riot Wick, `/dev: Bringing Mayhem to ARAM` (2025-10-06):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-bringing-mayhem-to-aram/>
- Riot, `/dev: Get Ready to Brawl` (2025-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-get-ready-to-brawl/>
- Riot, `/dev: Arena` (2023-06-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-arena/>
- Riot, `/dev: Arena Round Three` (2024-04-15):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-arena-round-three/>
- Riot, `/dev: Arena - the Grand Reckoning` (2025-02-07):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-arena-the-grand-reckoning/>
- Riot, `/dev: Leveling Up Arena` (2026-04-14):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-leveling-up-arena/>
- Riot Phlox, `/dev: Augmentmaxxing ARAM: Mayhem` (2026-05-27):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-augmentmaxxing-aram-mayhem/>
- Riot Maxw3ll, `/dev: State of Modes 2023` (2023-02-16):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-state-of-modes-2023/>
- Riot, `/dev: Mel Midscope` (2026-10-20):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-mel-midscope/>
- Riot Phroxzon, `Quick Gameplay Thoughts: 13.16` (2023-08-25):
  <https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-13-16/>
- Riot Axes, `Quick Gameplay Thoughts: 13.4` (2023-02-24):
  <https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-13-4/>
- Riot Phroxzon, `Quick Gameplay Thoughts: 7/29` (2022-07-29):
  <https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-7-29/>
- Riot, `/dev: 2024 Split 3 Gameplay Changes` (2024-09-10):
  <https://www.leagueoflegends.com/en-us/news/dev/dev-2024-split-3-gameplay-changes/>
- Valve, notas 7.41 (2026-03-24) y 7.42 (2026-11-18): <https://www.dota2.com/patches/7.41>,
  <https://www.dota2.com/patches/7.42>
- Valve, `Tinkering With Turbo` (2023-06-08):
  <https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5129083846337012326>
