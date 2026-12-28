# Sorora (ex-Solara) -- The Astral Cat Cleric / La Enchanter Gatuna

- **ID / Estado**: `ChampionId::Solara` -> renombrar a `Sorora` (`8`) | `En Diseno (Rig 3D + Stats Base implementados)`
- **Rol Principal / Secundario**: `Support` / `Enchanter`
- **Recurso**: `Mana` (`450` max)
- **Estilo de Ataque**: `Ranged` (`8.00m`, proyectil `SunBolt` vel `22.0`) -- Arma: `SunScepter`
- **Dificultad**: `Baja - Media`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Enchanter kemonomimi gatuna tipo Soraka que sostiene vivo a todo su equipo con curaciones constantes y castiga a los divers con una zona de silencio + root.
- **Direccion Visual**: Personaje femenino **kemonomimi gatuno** (orejas de gato bien visibles en el rig low-poly, cola movil, vestimenta luminosa de soporte/cleriga y cetro en forma de luna/sol).
- **Guino / Tono Meta**: Juego de palabras entre *Soraka* y *Sorora* (solidaridad / soporte que literalmente te salva la vida aunque te tires mal bajo torre).
- **Silueta y Paleta**: `height_scale: 0.97`, `body_width: 0.88`, oro/crema luminoso (`[226, 184, 76]`) con acento marfil/rosa pastel (`[255, 240, 214]`), orejas de gato y cetro brillante.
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

## 3. Kit de Habilidades (En Diseno -- Arquetipo Soraka)

### [P] Pasiva -- Instinto Felino / Salvation Sprint
- **Idea / Mecanica**: Gana un gran bonus de Velocidad de Movimiento (`+30% - 40%`) al correr hacia aliados con menos del `40%` de vida.

### [Q] -- Lluvia Estelar / Starcall
- **Idea / Mecanica**: Lanza una estrella en zona circular que inflige dano magico, ralentiza (`Slow`) y otorga a Sorora **regeneracion de vida + velocidad** durante `3.0s` (si cura con `W` mientras dura, transfiere parte de esa regeneracion al aliado).

### [W] -- Infusión Astral / Astral Heal
- **Idea / Mecanica**: Habilidad *point-and-click* sobre un **campeon aliado** (enfriamiento corto): sacrifica un pequeno porcentaje de la vida propia de Sorora (`~8% Max HP`) para **curar fuerte** al aliado.

### [E] -- Zona de Silencio / Equinox Snare
- **Idea / Mecanica**: Crea una zona magica instantanea en el suelo durante `1.5s`:
  - Todos los enemigos adentro quedan **Silenciados (`Silence`)** mientras pisen la zona (corta combos de `Mongo`, `Pyra`, `Jester` al instante).
  - Al expirar la zona (`1.5s`), explota e **inmoviliza (`Root` `1.25s`)** a todos los enemigos que sigan adentro.

### [R] Definitiva -- Bendicion Global / Wish
- **Idea / Mecanica**: Cura instantaneamente a **todos los campeones aliados del mapa** (curacion aumentada en `+50%` en aliados con menos del `40%` de vida).

---

## 4. Combos, Sinergias y Contrajuego
- **Combos clave**: `Q (pegar a enemigo) -> W (curar aliado con buff de Q)`; en peel: `E (Silencio debajo del diver) -> Q (Slow dentro de E para asegurar el Root)`.
- **Sinergias en 3v3**: Brutal con `Walldo`, `Pat'hovic` o `Kitena` convirtiendo peleas largas en un muro inmortal.
- **Debilidades / Contrajuego**: Enfocarse en Sorora primero (no puede curarse a si misma con `W`), y usar heridas graves / burst rapido de `Jester` o `Pyra`.
