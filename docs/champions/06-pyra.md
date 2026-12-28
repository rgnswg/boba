# Pyra -- Little Demon of the Ember / Demonia de la Brasa

- **ID / Estado**: `ChampionId::Pyra` (`5`) | `Implementado (Kit Completo + Rig 3D Nina Demonio Flotante)`
- **Rol Principal / Secundario**: `BurstMage` / `Combo Mage`
- **Recurso**: `Mana` (`440` max)
- **Estilo de Ataque**: `Ranged` (`8.20m`, proyectil `FireBolt` vel `22.0`) -- Arma: `FlameOrb` (orbe igneo flotante)
- **Dificultad**: `Media - Alta`

---

## 1. Fantasia, Tono Meta/OSRS y Silueta Visual
- **Fantasia en 1 frase**: Pequena nina demonio adorable y traviesa que levita por el puente batiendo sus alitas mientras incinera equipos enteros encadenando combos de fuego.
- **Direccion Visual**:
  - **Proporciones**: Muy petisa (`height_scale: 0.78`, `body_width: 0.84`, mas baja que Catch-o), levitando constantemente sobre el suelo (`+0.36m` con vaiven suave) mientras bate sus **alitas de demonio** en la espalda.
  - **Cabeza y Cabello**: **Peinado carre** oscuro con **flequillo espeso** que le cubre la frente y apenas deja ver sus ojos, piel y **dos cuernitos de demonio** curvos en tonos violetas.
  - **Vestimenta y Detalles Tiernos**: **Vestidito sencillo** oscuro-carmesi con cuello claro, medias/zapatitos oscuros y una **mochilita de conejo** blanca/rosada con orejitas largas en la espalda entre sus alitas violetas bien abiertas hacia los costados.
- **Paleta**: Negro-ciruela / carmesi oscuro (`[154, 42, 48]`), brasa naranja (`[242, 112, 38]`) y acentos blanco-crema/rosa pastel de su mochilita de conejo.
- **Voz Generativa (Murmullo)**: Registro agudo y travieso (`F0 = 262 Hz`).

---

## 2. Estadisticas Base (`champions/mod.rs`)

| Stat | Valor | Notas de Diseno |
|---|---|---|
| HP / Regen | `545` / `1.2/s` | Vida base mas baja (glass cannon) |
| Mana / Regen | `440` / `4.8/s` | Amplio pool de mana |
| AD / AP Base | `52` / `40` | Alto AP base |
| Armadura / MR | `22` / `30` | Muy vulnerable a dives fisicos |
| Vel. Ataque / Windup | `0.72` / `0.24s` | |
| Rango AA / Proyectil | `8.20m` / `(22.0, FireBolt)` | |
| Vel. Movimiento / Radio | `6.10` / `0.54m` | Hitbox compacta y flotante |

---

## 3. Kit de Habilidades (Implementado)

### [P] Pasiva -- Brasa Viva / Living Ember
- **Efecto**: Cada habilidad aplica `Encendido` (`PyraBurn`, `4.0s`, acumulable hasta `3` cargas). Al alcanzar `3` cargas sobre un objetivo, las brasas **detonan** en un area de `2.8m` infligiendo `95 + 55% AP` de dano magico y consumiendo las cargas. Ademas, golpear a un rival ya `Encendido` desbloquea el efecto bonus de cada habilidad segun el orden del combo.

### [Q] -- Lanza Ignea / Ignition Bolt
- **Stats**: `50 Mana` | `6.5s CD` | `0.14s` cast | `11.5m` alcance | `Line`
- **Efecto**: Proyectil lineal rapido de fuego (`75 + 65% AP` magico).
- **Bonus si el objetivo ya esta `Encendido`**: lo **Aturde (`Stun`) durante `1.35s`**.

### [W] -- Pilar de Ceniza / Cinder Pillar
- **Stats**: `65 Mana` | `8.5s CD` | `0.16s` cast | `9.5m` alcance | `CircleAoe (2.8m)`
- **Efecto**: Columna de fuego con retardo de `0.48s` que inflige `90 + 75% AP` (`Magic`).
- **Bonus si el objetivo ya esta `Encendido`**: `+25%` dano adicional y aplica `30% Slow` por `2.0s`.

### [E] -- Avivar / Fan the Flames
- **Stats**: `60 Mana` | `8.0s CD` | `0.10s` cast | `7.5m` alcance | `EnemyChampion` (point-and-click)
- **Efecto**: Inflige `65 + 55% AP` (`Magic`) al objetivo y propaga `Encendido` en un radio de `2.6m`.
- **Bonus si el objetivo ya esta `Encendido`**: el radio de propagacion y dano se duplica a **`5.0m`**, quemando a todo el equipo rival cercano.

### [R] Definitiva -- Esfera Incandescente / Pyroclasm Bounce
- **Stats**: `100 Mana` | `36.0s CD` | `0.18s` cast | `8.5m` alcance | `EnemyChampion` (point-and-click)
- **Efecto**: Bola de fuego teledirigida (`145 + 55% AP` magico + `Encendido`) que **rebota hasta 4 veces adicionales (5 impactos totales)** entre enemigos en `5.8m`, priorizando campeones (y si no hay otro enemigo cerca, puede rebotar hacia la propia Pyra para volver a lanzarse en duelos `1v1`!).

---

## 4. Combos, Sinergias y Contrajuego
- **Combo Pick / Stun rapido**: `E -> Q (Stun 1.35s) -> W (+25% dano + Detonacion de 3 cargas)`.
- **Combo Area Teamfight**: `W -> E (propagacion de 5.0m) -> R (5 rebotes + multiples detonaciones)`.
- **Combo Duelo 1v1**: `E -> Q (Stun) -> W -> R (rebota contra Pyra si esta a alcance)`.
- **Debilidades / Contrajuego**: Sin movilidad propia y muy fragil (`545 HP`); si falla `Q` queda expuesta a divers.
