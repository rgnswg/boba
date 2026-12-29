# BOBA Champion Roster (`docs/champions/ROSTER.md`)

Mapa general de los 10 campeones presentes en `crates/boba-sim/src/champions/mod.rs` y `crates/boba-client/src/rig.rs`.
BOBA abraza un tono **meta / satirico (sin cringe)** que combina la silueta OSRS-HD con arquetipos clasicos de MOBA reinterpretados con personalidad propia.

> Nota de migracion: los archivos `02`..`10` mantienen temporalmente sus nombres de archivo originales hasta que se renombren los identificadores `ChampionId` en Rust.

---

## Matriz del Roster

| # | Archivo | Nombre (Nuevo / ID actual) | Concepto / Fantasia | Rol | Arma / Rango | Recurso | Estado |
|---|---|---|---|---|---|---|---|
| 01 | `01-mongo.md` | **Mongo** (`Mongo`) | Monje del Puente | Fighter | Melee (`1.15m`) / `MonkStaff` | Energia (`200`) | Implementado (`P+QWER`) |
| 02 | `02-walldo.md` | **Walldo** (`Valkor`) | Guerrero grandote musculoso / rey del bodyblock (`W`) | Tank | Melee (`1.10m`) / `WarhammerShield` | Mana (`340`) | Implementado (Rework visual + W pendiente) |
| 03 | `03-kitena.md` | **Kitena** (`Sylva`) | Arquera clasica de fantasia sensual, especialista en kiteo | Marksman | Ranged (`8.60m`) / `FrostBow` | Mana (`320`) | Implementado (Rework visual + nombre pendiente) |
| 04 | `04-catcho.md` | **Catch-o** (`Krag`) | Automaton/robotico rustico de gancho + cebo taunt | Catcher | Melee (`1.25m`) / `CleaverHook` | Mana (`320`) | En Diseno (Rig + Stats) |
| 05 | `05-berso.md` | **Berso** (`Flint`) | Cowboy estilo Clint Eastwood con revolver, rango medio tipo Graves | Marksman | Ranged (`7.00-7.80m`) / Revolver | Mana (`340`) | En Diseno (Rig + Stats) |
| 06 | `06-pyra.md` | **Pyra** (`Pyra`) | Nina demonio petisa y flotante con alitas, cuernitos, flequillo y mochilita de conejo; combos de fuego | BurstMage | Ranged (`8.20m`) / `FlameOrb` | Mana (`440`) | Implementado (`P+QWER`) |
| 07 | `07-rick.md` | **Rick** (`Rick`) | Mago clasico Merlin/Gandalf glass cannon, escalado infinito (+0.5/+1 AP), portal hipnotico y confetis/espantasuegras en R | ControlMage | Ranged (`8.20m`) / Cetro Azul | Mana (`460`) | Implementado (`P+QWER`) |
| 08 | `08-jester.md` | **Jester** (`Jester`) | Arlequin asesino tipo Shaco con Reliquia de Vida truchada (bait ARAM), sigilo y backstab | Assassin | Melee (`1.00m`) / `TwinDaggers` | Energia (`200`) | Implementado (`P+QWER`) |
| 09 | `09-sorora.md` | **Sorora** (`Sorora`) | Support enchanter kemonomimi gatuno tipo Soraka (curas interactivas Q->W + silencio/root + wish global) | Support | Ranged (`8.00m`) / Cetro | Mana (`450`) | Implementado (`P+QWER`) |
| 10 | `10-pathovic.md` | **Pat'hovic** (`Pathovic`) | Coloso musculoso con casco de verdugo (Q hacha %HP + W salto Stun + E -AS + R cleanse 55% DR) | Juggernaut / Tank | Melee (`1.40m`) / `ExecutionerAxe` | Sin Mana (`0`) | Implementado (`P+QWER`) |

---

## Triangulo de Sinergias Actual (3v3 ARAM)

1. **Walldo + Mongo (Dive / Ancla)**: Walldo entra con `R (Salto Sismico)` y bloquea el paso con su espalda y `W`; Mongo salta gratis sobre Walldo con `W (Salvaguarda)` dando escudo a ambos y asegura `Q1` / `R (Wall-Slam)` a quemarropa.
2. **Walldo + Kitena (Front-to-Back / Wombo)**: La espalda ancha de Walldo (`0.74m+` con `W`) bloquea proyectiles por Kitena; `Walldo R (1.0s Airborne)` encadena con `Kitena R (hasta 2.4s Stun)` y `W (Escarcha)` para activar el `+15%` de dano pasivo.
3. **Mongo + Kitena (Pick / Peel Mutuo)**: `Kitena R` o `E (Root)` desde lejos regala `Mongo Q1` garantizado; en defensa, Mongo puede usar `W` hacia Kitena para darle escudo y patear con `R` al diver que se le tire encima.

---

## Como llevar un `.md` al codigo

1. Edita el `.md` del campeon completando `Stats`, `P / Q / W / E / R`, combos y edge cases.
2. Implementa `crates/boba-sim/src/champions/<nombre>.rs` (`SPELLS`, `cast`, pasiva y arribos de `ForcedMove` / `ProjectileEffect` si aplica).
3. Registra textos localizados EN/ES en `crates/boba-client/src/i18n/en.rs` y `es.rs`.
4. Ajusta su `VoiceProfile` y SFX en `crates/boba-client/src/audio.rs`.
5. Agrega tests deterministas en `crates/boba-sim/src/world/tests.rs` verificando combos, recasts, CC y reglas de colision.
