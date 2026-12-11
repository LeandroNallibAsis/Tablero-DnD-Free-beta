# Ingeniería inversa — Dungeondraft (referencia auxiliar)

> Fecha: 2026-12-11. Evidencia: `evidence/dungeondraft/`. Dungeondraft es de **megasploot**, **no** de Crosshead.

## 0. Alcance

- Software de escritorio de pago (USD 19.99, pago único, según el sitio). **No se compró ni se instaló ni se descargó** → **el editor nunca fue operado**. No hay ninguna función CONFIRMADA_DIRECTAMENTE.
- Todo es **CONFIRMADA_DOCUMENTACIÓN** con fuentes oficiales: `dungeondraft.net` (FAQ, features, VTT integrations), Modding API `megasploot.github.io/DungeondraftModdingAPI/`, wiki oficial en GitHub (`Quick-Guide`, `Custom-Assets-Guide`, `Dungeondraft-Modding`) y el importador enlazado `moo-man/FVTT-DD-Import` (esquema `.dd2vtt`).
- La API de modding describe nombres de clases/propiedades del editor (Godot/GDScript); no es documentación de usuario. La interpretación de la UI a partir de ella es inferida.
- El Community Manual enlazado es un `.docx` externo (Dropbox) no consultado.

## 1. Herramientas (todas CONFIRMADA_DOCUMENTACIÓN)

| Área | Capacidad | Procedural / Manual | Fuente | Tablero D&D |
|---|---|---|---|---|
| Terreno | Splatmap 4 ranuras (hasta 8), mezcla suave o texturizada, mezcla por altura en alfa | Pincel manual + mezcla procedural | `TerrainBrush`, Custom Assets | No existe (TER-001) |
| Materiales | Superficie continua con borde automático `_border.png` | Pincel + borde procedural | `MaterialBrush` | No existe |
| Cuevas | Excavar / abrir brecha; marching squares con aleatorización; muros y oclusores automáticos | Pincel + malla procedural | `CaveBrush`, `CaveMesh` | No existe |
| Generador de mazmorras/cuevas | "Built-in dungeon and cave generator" | **Procedural** | dungeondraft.net | No existe |
| Agua | Pincel o forma (rect/círculo/polígono), color profundo/superficial, borde automático | Mixto | `WaterBrush` | No existe |
| Caminos / acantilados | Spline con ancho, over/under, fade, `BlockLight` | Manual | `PathTool` | No existe |
| Montañas | **No hay herramienta dedicada**; se componen con terreno/paths/objetos | Manual | `Globals` | — |
| Suelos | Formas con *smart tiling* (4×4, 4×8, 8×8), muros perimetrales automáticos | Forma manual + tiling procedural | `FloorShapeTool` | No existe (EDI-001) |
| Patrones | Polígonos con patrón rotable | Manual | `PatternShapeTool` | No existe |
| Paredes | Polilíneas abiertas/cerradas, juntas, sombra, oclusión de luz | Manual | `WallTool` | Parcial (PAR-001; sin edición por segmento) |
| Puertas/ventanas | Sobre muro o libres; `Closed` bloquea luz; en Foundry `closed:true`→puerta | Manual (snap asistido) | `PortalTool` | Parcial (PAR-002/003) |
| Techos | Quickbox/manual; gable/hip/dormer; sombreado solar | Manual + sombreado procedural | `RoofTool` | Parcial (capa `roofs` sin autooculta) |
| Objetos | Posición/rotación/escala/capa/sombra/bloqueo de luz, colorable, tags | Manual | `ObjectTool` | Parcial (OBJ-001) |
| Dispersión | Pincel estocástico (rotación, escala, color, spread) | **Procedural** | `ScatterTool` | No existe |
| Prefabs y selección | Copiar/pegar, bloquear, `MakePrefab` | Manual | `PrefabTool`, `SelectTool` | No existe (MAP-004/005) |
| Niveles y capas | Varios niveles, comparar/superponer, capas bloqueadas y de usuario, over/under | Manual | `World`, `Level` | Parcial (CAP-001) |
| Luces | Ambiental + `Light2D` (rango, intensidad, color, máscara, sombras LOS) | Manual | `LightTool`, `Environment` | Parcial (ILU-001) |
| Ayudas | Rejilla, snap, medición, imagen de calco, filtros | Manual | `MapSettings`, `TraceImage` | Parcial |
| Exportación | PNG, JPEG, WEBP, **Universal VTT (.dd2vtt)**, mods; PPI, calidad, chunks, filtro imprimible | Procedural | `Exporter` | Importación existe; **exportación no** (MAP-003) |
| Packs | `.dungeondraft_pack`, 256 ppi, metadatos JSON, aviso de dependencia | — | Custom Assets Guide | Parcial (GAL-001; sin importación de packs) |
| Mods | `.ddmod` GDScript | — | Modding | No conviene (fuera de alcance) |

## 2. Formato `.dd2vtt` (CONFIRMADA_DOCUMENTACIÓN)

JSON con: `image` (Base64), `resolution` (`pixels_per_grid`, `map_size`, `map_origin`), `line_of_sight` (polilíneas), `objects_line_of_sight`, `portals` (`bounds`, `closed`), `lights` (`position`, `range`, `intensity`, `color`). Integraciones: Foundry, Encounter+, D20Pro, MapTool, Arkenforge, Fantasy Grounds Unity, Roll20 (importador). Roll20 también documenta importación UVTT con luces.

## 3. Requisitos del sistema (sitio oficial)
Windows 10 64-bit o Ubuntu, OpenGL 3, 4 GB RAM, 200 MB. Sin ARM64.

## 4. Capturas
`dungeondraft_step_2_shot_1` (portada), `step_6_shot_1/2` (features, VTT), `step_68_shot_1_faq_modal`, `step_43_shot_1_custom_assets`, `step_112_shot_1_quick_guide`, `step_114_shot_1_modding_api_exporter`, `step_62_shot_1_fvtt_dd_import_readme`.

## 5. Lecciones
- El flujo "suelo → muros → luz automáticos" es el mayor ahorro de tiempo.
- El esquema `.dd2vtt` es un contrato simple y documentado para exportar; permite interoperar sin dependencia.
