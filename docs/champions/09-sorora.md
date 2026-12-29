# Sorora -- The Astral Cat Cleric / La Enchanter Gatuna

- **ID / Estado**: `ChampionId::Sorora` (`8`) | **Implementado (`P+QWER` + Rig 3D Kemonomimi + VFX/SFX)**
- **Rol Principal / Secundario**: `Support` / `Enchanter`
- **Recurso**: `Mana` (`450` max)
- **Estilo de Ataque**: `Ranged` (`8.00m`, proyectil `SunBolt` vel `22.0`) -- Arma: `SunScepter`
- **Dificultad**: `Baja - Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Enchanter kemonomimi gatuna tipo Soraka que sostiene vivo a todo su equipo con curaciones interactivas (bucle Q -> W con costo de vida, sin curacion pasiva infinita sin riesgo) y castiga a los divers con una zona de silencio + root.
- **Direccion Visual**: Personaje femenino **kemonomimi gatuno** (orejas de gato castanas con interior rosa pastel, cabello marron despeinado en capas, cola gatuna animada en el Bone 2, vestidito femenino perla/lavanda con botitas y cetro dorado).
- **Guino / Tono Meta**: Juego de palabras entre *Soraka* y *Sorora* (solidaridad / soporte que literalmente te salva la vida aunque te tires mal bajo torre).
- **Silueta y Paleta**: `height_scale: 0.96`, `body_width: 0.84`, vestido perla-crema (`[236, 226, 240]`) con faja/detalles lavanda (`[138, 98, 178]`) y broche dorado, cabello marron castano despeinado en capas, orejas de gato y cola movil.
- **Voz Generativa (Murmullo)**: Registro agudo, calido y suave (`F0 = 248 Hz`).

---

## 2. Estadisticas Base Actuales (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `565` / `1.5/s` | |
| Mana / Regen | `450` / `5.2/s` | Mayor regeneracion de mana del juego |
| AD / AP Base | `50` / `35` | |
| Armadura / MR | `26` / `32` | |
| Vel. Ataque / Windup | `0.72` / `0.24s` | |
| Rango AA / Proyectil | `8.00m` / `(22.0, SunBolt)` | |
| Vel. Movimiento / Radio | `6.10` / `0.58m` | `ghosted_passive: false` |

---

## 3. Kit de Habilidades Implementado (`crates/boba-sim/src/champions/sorora.rs`)

### [P] Pasiva -- Instinto Felino / Feline Instinct
- **Mecanica**: Gana `+25%` de Velocidad de Movimiento (`BuffKind::SororaSprint`) siempre que un campeon aliado vivo este por debajo del `45%` de vida.

### [Q] -- Lluvia Estelar / Starcall
- **Costo / CD / Rango**: `45 Mana` | `5.5s CD` | `8.5m` rango | `2.3m` radio (`0.42s` delay).
- **Mecanica**: Invoca una estrella que inflige `75 + 50% AP` dano magico y aplica `30% Slow` (`1.8s`). Si impacta a un campeon enemigo (o dummy), cura a Sorora por `60 + 35% AP` y le otorga **Rejuvenecimiento** (`3.5s`, `+15% MS` + potencia la siguiente `W`).

### [W] -- Infusion Astral / Astral Heal
- **Costo / CD / Rango**: `35 Mana` + `10% Vida Max` (`5%` con Rejuvenecimiento) | `3.2s CD` | `6.0m` dirigido (`AllyChampionOrSelf`).
- **Mecanica**: Cura a un campeon aliado por `125 + 65% AP` (`+45 + 25% AP` extra si tiene Rejuvenecimiento, consumiendolo). Si se lanza sobre si misma, otorga un escudo modesto (`55 + 30% AP`, `2.5s`) para evitar autocuracion infinita sin riesgo.

### [E] -- Zona de Silencio / Equinox Snare
- **Costo / CD / Rango**: `65 Mana` | `14.0s CD` | `8.5m` rango | `2.8m` radio (`1.5s`).
- **Mecanica**: Inflige `60 + 40% AP` dano magico inicial y mantiene **Silenciados (`Silence`)** a todos los enemigos dentro de la zona. Al expirar (`1.5s`), inflige `70 + 45% AP` dano magico e **Inmoviliza (`Root` `1.35s`)** a todos los enemigos que sigan adentro.

### [R] Definitiva -- Bendicion Global / Global Wish
- **Costo / CD**: `100 Mana` | `48.0s CD` | Global.
- **Mecanica**: Cura instantaneamente a **todos los campeones aliados vivos del mapa** por `160 + 60% AP` (`+50%` en aliados con menos del `40%` de vida) y limpia `Slow` y `Silence`.

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `Q (pegar a enemigo para Rejuvenecimiento) -> W (curar aliado pagando mitad de vida y curando extra)`; en peel: `E (Silencio debajo del diver) -> Q (Slow dentro de E para asegurar el Root)`.
- **Sinergias en 3v3**: Brutal con `Walldo`, `Pat'hovic` o `Kitena` convirtiendo peleas largas en un muro inmortal.
- **Debilidades / Contrajuego**: Enfocarse en Sorora primero (cada `W` drena su propia vida y tiene que exponerse para acertar `Q`), y usar burst rapido de `Jester` o `Pyra`.
