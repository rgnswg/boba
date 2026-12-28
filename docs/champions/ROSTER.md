# BOBA Champion Roster (`docs/champions/ROSTER.md`)

Mapa general de los 10 campeones presentes en `crates/boba-sim/src/champions/mod.rs` y `crates/boba-client/src/rig.rs`.
Copia `_TEMPLATE.md` para crear campeones nuevos o edita directamente cualquiera de las fichas `04` a `10` para disenar sus kits.

---

## Matriz del Roster

| # | Archivo | Campeon | Titulo (ES / EN) | Rol | Estilo / Arma | Recurso | Estado |
|---|---|---|---|---|---|---|---|
| 01 | `01-mongo.md` | **Mongo** | Monje del Puente / Monk of the Bridge | Fighter | Melee (`1.15m`) / `MonkStaff` | Energia (`200`) | Implementado (`P+QWER`) |
| 02 | `02-valkor.md` | **Valkor** | Bastion Acorazado / Ironclad Bastion | Tank | Melee (`1.10m`) / `WarhammerShield` | Mana (`340`) | Implementado (`P+QWER`) |
| 03 | `03-sylva.md` | **Sylva** | Guardabosques Glacial / Frostwood Ranger | Marksman | Ranged (`8.60m`) / `FrostBow` | Mana (`320`) | Implementado (`P+QWER`) |
| 04 | `04-krag.md` | **Krag** | El Ganchero / The Butcher Hook | Catcher | Melee (`1.25m`) / `CleaverHook` | Mana (`320`) | Esqueleto (Rig + Stats) |
| 05 | `05-flint.md` | **Flint** | Artillero de Polvora / Powder Gunner | Marksman | Ranged (`7.80m`) / `TwinPistols` | Mana (`340`) | Esqueleto (Rig + Stats) |
| 06 | `06-pyra.md` | **Pyra** | Hija de la Brasa / Ember Daughter | BurstMage | Ranged (`8.20m`) / `FlameOrb` | Mana (`440`) | Esqueleto (Rig + Stats) |
| 07 | `07-zephyr.md` | **Zephyr** | Arcanista de Tormenta / Storm Arcanist | ControlMage | Ranged (`8.20m`) / `StormStaff` | Mana (`460`) | Esqueleto (Rig + Stats) |
| 08 | `08-nyx.md` | **Nyx** | Sombra Carmesi / Crimson Shade | Assassin | Melee (`1.00m`) / `TwinDaggers` | Energia (`200`) | Esqueleto (Rig + Stats) |
| 09 | `09-solara.md` | **Solara** | Cleriga Solar / Sun Cleric | Support | Ranged (`8.00m`) / `SunScepter` | Mana (`450`) | Esqueleto (Rig + Stats) |
| 10 | `10-vexar.md` | **Vexar** | Senor de la Cripta / Crypt Lord | Juggernaut | Melee (`1.40m`) / `CryptMace` | Sin Mana (`0`) | Esqueleto (Rig + Stats) |

---

## Triangulo de Sinergias Actual (3v3 ARAM)

1. **Valkor + Mongo (Dive / Ancla)**: Valkor entra con `R (Salto Sismico)` y absorbe el foco con `W` + escudo pasivo; Mongo salta gratis sobre Valkor con `W (Salvaguarda)` dando escudo a ambos y asegura `Q1` / `R (Wall-Slam)` a quemarropa.
2. **Valkor + Sylva (Front-to-Back / Wombo)**: El cuerpo ancho de Valkor (`0.74m`) bloquea proyectiles por Sylva; `Valkor R (1.0s Airborne)` encadena con `Sylva R (hasta 2.4s Stun)` y `W (Escarcha)` para activar el `+15%` de dano pasivo.
3. **Mongo + Sylva (Pick / Peel Mutuo)**: `Sylva R` o `E (Root)` desde lejos regala `Mongo Q1` garantizado; en defensa, Mongo puede usar `W` hacia Sylva para darle escudo y patear con `R` al diver que se le tire encima.

---

## Como llevar un `.md` al codigo

1. Edita el `.md` del campeon completando `Stats`, `P / Q / W / E / R`, combos y edge cases.
2. Implementa `crates/boba-sim/src/champions/<nombre>.rs` (`SPELLS`, `cast`, pasiva y arribos de `ForcedMove` / `ProjectileEffect` si aplica).
3. Registra textos localizados EN/ES en `crates/boba-client/src/i18n/en.rs` y `es.rs`.
4. Ajusta su `VoiceProfile` y SFX en `crates/boba-client/src/audio.rs`.
5. Agrega tests deterministas en `crates/boba-sim/src/world.rs` verificando combos, recasts, CC y reglas de colision.
