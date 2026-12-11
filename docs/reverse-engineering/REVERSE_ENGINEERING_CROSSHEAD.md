# IngenierÃ­a inversa â€” Crosshead Studios / Nimblehold

> Fecha: 2026-12-11. Evidencia: `evidence/crosshead/` (prefijo `crosshead_step_N[_shot_M].png`).

## 0. Cuatro entidades distintas

| Entidad | QuÃ© es | Fuente |
|---|---|---|
| **Crosshead Studios** | Estudio/marca de arte TTRPG: battlemaps, tokens top-down, aventuras, terreno de cartÃ³n, objetos mÃ¡gicos | `crossheadstudios.com` (observado) |
| **Paquetes artÃ­sticos Crosshead para Dungeondraft** | Assets pintados (10.000+ combinados segÃºn el sitio) para cargarse **dentro de Dungeondraft** | `/dungeondraft/` (observado) |
| **Nimblehold** | Software de mapas propio de Crosshead (Godot 4.6 segÃºn devlog v4.0), escritorio Win/Mac/Linux, beta privada Patreon + wishlist Steam | `/nimblehold/`, devlogs |
| **Dungeondraft** | Programa de **terceros** (megasploot). Ver [REVERSE_ENGINEERING_DUNGEONDRAFT.md](./REVERSE_ENGINEERING_DUNGEONDRAFT.md) | â€” |

## 1. Acceso y limitaciones

- **No existe demo web ni editor de Nimblehold.** `/nimblehold/` contiene texto, un video de YouTube embebido, banner de wishlist Steam y 6 GIFs.
- Las compilaciones beta estÃ¡n tras **Patreon** (Party Tier $20/mes; entradas del blog `$1+`). **No se accediÃ³ ni se intentÃ³ evadir.** Estado: **INACCESIBLE**.
- **Todo lo de Nimblehold es auditorÃ­a documental**; ninguna funciÃ³n es CONFIRMADA_DIRECTAMENTE.
- Capturas del scroll por `OBJECTS/HILLS/RIVERS/ROADS/BUILDING` fallaron (`CAPTURE_FAILED: could not mask restricted cross-origin subframes`) por el video pegajoso; esas secciones se verificaron por DOM y por URL de GIF oficial.
- 3 imÃ¡genes del devlog v6.0 (`c10.patreonusercontent.com`) devolvieron HTTP 400.
- Sin videos propios; los de YouTube se enlazan, no se descargan.

## 2. Observado directamente en el sitio web

- NavegaciÃ³n: `NIMBLEHOLD`, `BATTLEMAPS`, `DUNGEONDRAFT`, `BONUS QUEST`, `PATRONS`, buscador (`crosshead_step_2_shot_1`).
- Hero con video `x3E9kvvUN6Y` "Nimblehold - A Fantasy Mapmaking Showcase": "integrated dynamic lighting and animated artâ€¦ create animated battlemaps on the fly".
- `/dungeondraft/`: anclas `FREE CONTENT`, `ANIMATED BATTLEMAPS`, `USERMADE MAPS`, `UPDATES`, lista de packs (Seasons, Buildings, Sea/Garden/Giant, Team Project, Region Maps, Nature, Ruins), formulario de mailing list de pack gratis, `LOAD MORE` (`step_8_shot_1`, `step_50_shot_1`, `step_54_shot_1..2`).
- Filtros en `/bonusquest/` y `/usermademaps/` (`step_64`).

## 3. Funciones de Nimblehold (documentadas)

| Herramienta | ClasificaciÃ³n | Detalle documentado | Procedural/Manual | Estado en Tablero D&D |
|---|---|---|---|---|
| Colinas/montaÃ±as (`HILLS`, "Mountain Tool" 2025-11-29) | ANUNCIADA (GIF oficial + devlog) | Pintar laderas adaptativas, cortar/mover partes, pintar sobre/bajo; laderas transitables y excavar mazmorras debajo = en hoja de ruta | Mixto: forma pintada, sombreado procedural | No existe (TER-002) |
| Agua/rÃ­os | ANUNCIADA | RÃ­os animados pintables, puentes automÃ¡ticos al cruzar camino, **cascadas automÃ¡ticas** en laderas, recolor, fusiÃ³n, muelles, ondas por cuerpo | Mixto | No existe (TER-003) |
| Costas | ANUNCIADA (futuro) | Mencionado como previsto en devlog 2025-09-26 | â€” | No existe |
| Caminos | ANUNCIADA | Spline editable, texturas que funden con el terreno, snap-to-grid (v4.0) | Manual (trazo) + fusiÃ³n procedural | No existe (TER-004) |
| Terrenos | ANUNCIADA | Terreno borrable/divisible; objetos se actualizan al mover el terreno; sistema de estaciones; suelos con borde y plataformas elevadas con sombra (v5.0) | Mixto | No existe (TER-001) |
| Objetos | ANUNCIADA | Colocar individual, en grupo o por Ã¡rea segÃºn categorÃ­a | Manual + generaciÃ³n por Ã¡rea | Parcial (OBJ-001) |
| Paredes/edificios | ANUNCIADA | v4.0 muros por spline con altura, almenas, doble cara; v6.0 modo edificio (suelos, techos, paredes, portales, escaleras) | Manual (forma) + generaciÃ³n | No existe (EDI-*, PAR-004) |
| Multinivel y techos | ANUNCIADA como **no incluido** en v6.0 | Texto oficial: "multi-level buildings and roofs" en camino | â€” | Parcial (capa `roofs` plana) |
| IluminaciÃ³n interior | ANUNCIADA | Luces con altura/color; luz exterior a travÃ©s de puertas/ventanas (v5.0/v6.0) | Manual | Parcial (ILU-001) |
| Grupos y prefabs; copiar-pegar edificios | ANUNCIADA | v4.0/v6.0 | Manual | No existe (MAP-004/005) |
| Recoloreado modular | ANUNCIADA | 1350 assets modulares recoloreables por parte | Manual | No existe (OBJ-002) |
| ExportaciÃ³n de mapas animados para VTT | ANUNCIADA | `/patrons/`: "exports animated maps for any VTT"; **formatos no detallados** | â€” | No existe (AMB-003) |
| Sistema de sombras integrado | ANUNCIADA | `/patrons/` y v4.0 (color de sombra) | Procedural | Parcial (solo 3D) |
| Steam | CONFIRMADA (enlace) / fecha y precio NO_VERIFICADA | `store.steampowered.com/app/4693100` | n/a | n/a |

Devlogs consultados (fechas segÃºn el sitio): 2025-09-26, 2025-11-29, 2025-12-30, 2026-02-05, 2026-03-20, 2026-04-08, 2026-06-05, 2026-07-10, 2026-10-02.

## 4. Responsive del sitio web

| Viewport | ObservaciÃ³n |
|---|---|
| 1728Ã—864 | Header de 1 fila |
| 1280Ã—800 / 1024Ã—768 | `PATRONS` salta a 2.Âª lÃ­nea; **en la portada el hero oscuro se superpone al header y tapa `PATRONS` y la mitad inferior del logo** (`crosshead_step_38_shot_2`) |
| 850Ã—700 | Logo centrado + 5 enlaces en 1 fila, se oculta el icono de bÃºsqueda, sin hamburguesa |

## 5. Aprendizajes para Tablero D&D

- Separar **geometrÃ­a lÃ³gica** (colisiÃ³n/visiÃ³n) de **geometrÃ­a visual** (altura, sombra): Nimblehold la pinta pero la expone a la iluminaciÃ³n.
- Animar **assets individuales** (3â€“5 s) en lugar de mapas completos reduce peso en VTT.
- No copiar assets ni nombres: recursos propios.
