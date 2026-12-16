# Hoja de Ruta de Desarrollo por Fases — Tablero D&D

> **Repositorio:** `LeandroNallibAsis/Tablero-DnD-Free-beta`<br>
> **Última actualización:** 2026-12-15<br>
> **Rama base:** `main` (`067631865d54fbdd854674aac99c812b621a7b2a`, con PR #19, Hito `S1` completo, PR #20 `S2-A` y PR #21 `S2-B` fusionados)<br>
> **Documento hermano:** [MASTER_FEATURE_CATALOG.md](./MASTER_FEATURE_CATALOG.md)<br>
> **Base comparativa externa (PR #15):** [MASTER_REFERENCE_SPECIFICATION.md](./reverse-engineering/MASTER_REFERENCE_SPECIFICATION.md) · [Nivel20](./reverse-engineering/REVERSE_ENGINEERING_NIVEL20.md) · [Roll20](./reverse-engineering/REVERSE_ENGINEERING_ROLL20.md) · [QuarkMat](./reverse-engineering/REVERSE_ENGINEERING_QUARKMAT.md) · [Crosshead/Nimblehold](./reverse-engineering/REVERSE_ENGINEERING_CROSSHEAD.md) · [Dungeondraft](./reverse-engineering/REVERSE_ENGINEERING_DUNGEONDRAFT.md)<br>
> **Estado de ejecución:** Etapa 0 **aprobada y fusionada** (PR #9). **Hito S1 global (`S1-A`..`S1-F`), `S2-A` (proyección autoritativa de visibilidad espacial, PR #20 `9449038`) y `S2-B` / `FOG-001` (memoria explorada persistente por jugador/escena en servidor + tablero 2D, PR #21 `0676318`) completados e integrados en `main`** (con integración de memoria explorada y máscara real de niebla en 3D diferida a `B3D-004`); el **Hito `S2` global** permanece **parcial** (con `S2-A` y `S2-B` completados; restan puertas secretas `PAR-002`, «Ver como jugador» `VIS-004`, luz/darkvision `ILU-002`/`VIS-002` y niebla 3D `B3D-004`) y **`S3`** permanece pendiente.

---

## 1. Mapa de Dependencias entre Etapas y Línea Paralela de Seguridad

> **Regla de dependencias reales:** Ninguna tarea puramente visual, geométrica o de interfaz cliente queda bloqueada por seguridad. Solo se bloquean detrás de `S1-E`, `S1-F`, `S2` o `S3` las capacidades con dependencia técnica concreta de validación en servidor, RNG autoritativo, filtrado de visibilidad o seguridad de archivos.

```mermaid
flowchart TD
    E0["Etapa 0: Auditoría y Referencias (Aprobada PR #9 + PR #15)"] --> E1A["Etapa 1A: Geometría, paridad 3D cliente y UX compacta (Paralela)"]
    E0 --> E2A["Etapa 2A: Visor flotante de dados, preferencias, SFX y barra rápida (Paralela)"]
    E0 --> E4P["Etapa 4A: Prototipo local Editor de Mapas 2D (Paralela)"]

    S1D["S1-A..D: Auth, Authz REST/WS, Aislamiento y /gmroll (Completados en main)"] --> S1E["S1-E (Completado PR #17): Validación payloads, rangos, /w, colisiones y Option&lt;Option&lt;T&gt;&gt;"]
    S1D --> S1F["S1-F (Completado PR #18): RNG autoritativo servidor (iniciativa, patrullas, recargas)"]
    S1D --> S2["Hito S2 (Parcial): S2-A y S2-B/FOG-001 en main; restan PAR-002, VIS-004 y B3D-004"]
    S1D --> S3["Hito S3 (Pendiente): Seguridad de recursos, URLs/MIME y subida binaria"]

    E1A --> E1B["Etapa 1B: Movimiento avanzado, puertas Locked y barreras unidireccionales (Desbloqueada por S1-E)"]
    S1E -.->|"Desbloqueada"| E1B

    E2A --> E2B["Etapa 2B: Prompt grupal iniciativa y /sr, /ssr (RNG S1-F y /w S1-E listos)"]
    S1F -.->|"RNG listo"| E2B
    S1E -.->|"Validación /w lista"| E2B

    E1B --> E3["Etapa 3: Resolución automática de combate y daño desde chat"]
    E2B --> E3
    S1F -.->|"RNG base listo"| E3

    E4P --> E4B["Etapa 4B: Publicación segura y bibliotecas del Editor"]
    S1E -.->|"Guardado validado listo"| E4B
    S3 -.->|"Bloquea assets/importación"| E4B

    E1B --> E5["Etapa 5: Iluminación bright/dim, visibilidad y niebla autoritativa"]
    S2 -.->|"Bloquea filtrado y Ver como jugador"| E5

    E1A --> E6["Etapa 6: Experiencia 3D avanzada (niebla 3D, elevaciones, GLB)"]
    E4B --> E6
    E5 --> E6
    S2 -.->|"Bloquea B3D-004"| E6
    S3 -.->|"Bloquea B3D-005"| E6

    E3 --> E7["Etapa 7: Integración general, SQLite async y auditoría final"]
    E6 --> E7
    S3 -.->|"Bloquea cierre"| E7
```

### Clasificación de carriles de trabajo (7 tipos de dependencia)

| Carril | Alcance | Ejemplos de IDs del catálogo |
|---|---|---|
| **1. Paralelo sin bloqueo de seguridad** | Geometría pura, UI cliente, paridad táctica 3D cliente, exportación cliente `.dd2vtt`/JSON, prototipo local del editor | `MOV-004`, `MOV-005`, `MED-001`, `MED-003`, `MED-004`, `B3D-002`, `B3D-003`, `DAD-003`, `DAD-004`, `AMB-002`, `UX-004`, `MAP-001`, `MAP-003` (export), `PER-005` |
| **2. Completado en `S1-E` (base habilitante)** | Validación de payloads (`Option<Option<T>>`), rangos económicos, colisiones contra muros/puertas en servidor, `/w` y guardado validado REST/WS | `SEG-002`, `TOK-001`, `INV-002`, `CHT-002` (`/w` listo), base `MOV-001`–`MOV-003` (`S1-E`) |
| **3. Completado en `S1-F` (RNG servidor)** | RNG autoritativo en servidor (`dice.rs`) para iniciativa (`roll_initiative`), patrullas y recargas (`roll_recharge`), más ataque/daño vía `roll_dice` | `DAD-001`, `ATA-001`, `INI-001` (base RNG en `S1-F`) |
| **4. Requiere `S2`** | Filtrado autoritativo por rol y línea de visión (capa `gm`, `hide_name`, pines/handouts ocultos, puertas `Secret`, niebla/tokens ocultos) | `SEG-004` (S2), `FOG-002`, `CAP-001`, `TOK-004`, `VIS-001`, `VIS-002`, `VIS-004`, `ILU-002`, `OBJ-003`, `CHT-004`, `B3D-004` |
| **5. Requiere `S3`** | Validación de URLs/MIME en servidor, subida binaria segura y carga de recursos/modelos externos | `SEG-005`, `GAL-001`, `GAL-003`, `B3D-005`, `MAP-003`/`MAP-009` (importación), `AMB-003`, `SYN-003` |
| **6. Requiere varias etapas previas** | Capacidades integradoras que combinan combate, editor, iluminación o 3D completo | Etapa 3 (`1B` + `2B` + `S1-E/F`), Etapa 6 (`1A` + `4B` + `5` + `S2/S3`), Etapa 7 (`3` + `6` + `S3`) |
| **7. Requiere decisión de diseño** | Definición funcional o arquitectónica previa a implementar | `B2D-004` (hex), `DAD-002` (macros), `CAM-003` (nick/failover DM), `AMB-003` (mapas animados), `B3D-007` (terreno IA `descartado`) |

---

## 2. Etapas de Desarrollo Ordenadas

### Etapa 0 — Documentación, Auditoría Base e Ingeniería Inversa *(Aprobada — PR #9 + PR #15)*
- **Objetivo:** Consolidar la línea base verificada del repositorio (`PR #9`), el progreso real de seguridad (`S1-A..S1-D`) y la especificación comparativa obtenida de las cinco plataformas de referencia (`PR #15`).
- **Entregables:** [MASTER_FEATURE_CATALOG.md](./MASTER_FEATURE_CATALOG.md), [PHASE_ROADMAP.md](./PHASE_ROADMAP.md) y [docs/reverse-engineering/](./reverse-engineering/MASTER_REFERENCE_SPECIFICATION.md).
- **Criterios de aceptación (cumplidos):** Etapa 0 fusionada en `PR #9`; `S1-A` (`PR #11`), `S1-B` (`f95669c`), `S1-C` (`PR #13`) y `S1-D` (`PR #14`) fusionados; investigación comparativa fusionada en `PR #15`.

---

### Etapa 1 — Movimiento Táctico, Medición y Paridad Visual Cliente

#### Subetapa 1A — Geometría, Paridad Táctica 3D Cliente y UX Compacta *(Paralela — sin bloqueo de seguridad)*
- **Prioridad:** Alta (`B3D-002`, `B3D-003`, `MED-*`, `MOV-004`, `UX-004`).
- **Trazabilidad documental:** [QuarkMat](./reverse-engineering/REVERSE_ENGINEERING_QUARKMAT.md) (regla multi-unidad, AoE 3D fijables, ping `Alt+Click`, colapso solo-icono `850×700`); [Nivel20](./reverse-engineering/REVERSE_ENGINEERING_NIVEL20.md) (estela de movimiento, presets FPS/calidad); [Roll20](./reverse-engineering/REVERSE_ENGINEERING_ROLL20.md) (waypoints).
- **Objetivo:** Completar el motor puro de geometría táctica, llevar las herramientas tácticas 2D al tablero 3D en el cliente y evitar compresión del lienzo en pantallas pequeñas (`850×700`).
- **Alcance e IDs cubiertos:**
  - `MED-001`, `MED-003`, `MED-004`, `MOV-004`, `MOV-005`: módulo puro `client/src/lib/geometry.ts` y `client/src/lib/aoe.ts` (reglas `dnd5e`, `euclidean`, `manhattan`, `free`), medición simultánea `ft`/`m`/`casillas`, waypoints con consumo frente a `sheet.speed`, estela/interpolación visual e intersección geométrica AoE.
  - `B3D-001`, `B3D-002`, `B3D-003`: recálculo dinámico de `groundGeo` al cambiar rejilla/mapa, botón `Restablecer vista`, y paridad en `VttBoard3D.svelte` para regla multi-unidad, AoE fijables con borrado individual (`Borrar lo mío`/`Borrar todo`), ping `Alt+Click` y cancelación con `Escape`.
  - `UX-004`: presets de calidad/FPS (`30/60/100/MAX`, `Sólo 2D..Alta`) y colapso de barra superior a solo-icono en `≤850 px` (inspirado en QuarkMat y Nivel20 VTT).
- **Archivos previsibles:** `client/src/lib/geometry.ts`, `client/src/lib/aoe.ts`, `client/src/board/VttBoard.svelte`, `client/src/board/VttBoard3D.svelte`, `client/src/App.svelte`, `client/src/app.css`.
- **Dependencias reales:** Etapa 0 aprobada. **Bloqueo de seguridad:** Ninguno (trabajo paralelo de cliente).
- **Riesgos:** Divergencia entre coordenadas 2D (Pixi) y 3D (Three.js) o consumo GPU en equipos modestos; mitigar compartiendo funciones puras en `geometry.ts` y limitando FPS/calidad en `UX-004`.
- **Criterios de aceptación:** Regla y AoE devuelven idénticas métricas (`ft/m/cas`) e intersecciones en 2D y 3D; `Escape` cancela sin emitir WS; sin compresión ni solapamientos en `1728×864`, `1280×800`, `1024×768`, `850×700` (temas claro y oscuro).
- **Pruebas necesarias:** `npm run check`, `npm run build`, pruebas unitarias `node --test` para `geometry.ts`/`aoe.ts` y pruebas visuales 2D/3D en las 4 resoluciones.
- **Ramas pequeñas sugeridas:**
  1. `feat/tactical-geometry-and-waypoints` (`MOV-004`, `MOV-005`, `MED-001`, `MED-004`)
  2. `feat/3d-tactical-tools-and-grid-resize` (`B3D-002`, `B3D-003`)
  3. `feat/ux-quality-fps-and-compact-850` (`UX-004`)

#### Subetapa 1B — Movimiento Avanzado, Rollback Cliente y Barreras Unidireccionales *(Desbloqueada tras completar `S1-E`)*
- **Prioridad:** Alta (`MOV-001`–`MOV-003`, `MOV-006`, `PAR-001`–`PAR-003`).
- **Trazabilidad documental:** [Roll20](./reverse-engineering/REVERSE_ENGINEERING_ROLL20.md) (*One-Way Barriers*, *Locked* doors, *Lines Block Movement*).
- **Objetivo:** Completar en cliente el rollback visual y los tipos avanzados de barreras sobre la validación autoritativa ya incorporada en `S1-E`.
- **Alcance e IDs cubiertos:**
  - `S1-E` (**Completado** en `security/s1-e-server-input-validation`): `SEG-002`, `TOK-001`, `INV-002`, `deserialize_double_option` en `UpdateToken`, validación de `NaN`/`Infinity` y rangos positivos en `BuyShopItem`/`GrantLoot`/`MoveToken` y bloqueo básico de muros/puertas cerradas en servidor.
  - Pendiente en `feat/authoritative-movement-and-oneway-barriers` (`MOV-001`–`MOV-003`, `MOV-006`, `PAR-001`–`PAR-003`): rollback visual de arrastre tras `move_blocked`, soporte en servidor para huella `size > 1`, puertas `Locked` y barreras unidireccionales (`PAR-003`), y desplazamiento por teclado (`MOV-006`).
- **Archivos previsibles:** `server/src/protocol.rs`, `server/src/ws.rs`, `server/src/validation.rs`, `client/src/board/VttBoard.svelte`, `client/src/board/VttBoard3D.svelte`.
- **Dependencias reales:** Subetapa 1A + `S1-E` (**Completado**). **Bloqueo de seguridad:** Ninguno pendiente en `S1-E`.
- **Riesgos:** Rebotes visuales si cliente y servidor discrepan en geometría de pared; mitigar unificando algoritmo de intersección segmento-caja y probando casos límite.
- **Criterios de aceptación:** Puertas `Locked`, barreras `one-way`, huella `size > 1` y rollback visual en cliente operan de forma consistente con la validación del servidor ya probada en `s1e_validation.rs`.
- **Pruebas necesarias:** `cargo test`, `npm run check`, pruebas cliente de rollback y teclado (`MOV-006`).
- **Ramas pequeñas sugeridas:**
  1. `security/s1-e-server-input-validation` (`SEG-002`, `TOK-001`, `INV-002`, colisión base y `/w`) — **Completada**
  2. `feat/authoritative-movement-and-oneway-barriers` (`MOV-001`–`MOV-003`, `MOV-006`, `PAR-001`–`PAR-003`)

---

### Etapa 2 — Experiencia de Dados, Tiradas Rápidas y Comunicación

#### Subetapa 2A — Visor Flotante de Dados, Preferencias, Barra Rápida y SFX *(Paralela — sin bloqueo de seguridad)*
- **Prioridad:** Alta (`DAD-003`, `DAD-004`, `PER-005`, `ATA-002`, `AMB-002`).
- **Trazabilidad documental:** [Nivel20](./reverse-engineering/REVERSE_ENGINEERING_NIVEL20.md) (cajón/ventana flotante de dados y pestaña `Acciones`); [QuarkMat](./reverse-engineering/REVERSE_ENGINEERING_QUARKMAT.md) (`Tiradas rápidas` 1-clic por ficha).
- **Objetivo:** Mostrar resultados de dados en tiempo real sin interrumpir la pestaña lateral activa y mejorar los accesos rápidos del jugador.
- **Alcance e IDs cubiertos:**
  - `DAD-003`, `DAD-004` (Anexo B): unificar `handleQuickRoll()` y `handleRollFormula()`, añadir selector por usuario (`chat`, `floating`, `both`), ventana flotante superior derecha (compacta/ampliada, minimizar, historial) y preferencias de animación y SFX (reparando `'spell'` → `'thunder'` en `AMB-002`).
  - `PER-005`, `ATA-002`: exponer salvaciones contra la muerte en `TokenActionBar` y botones rápidos 1-clic configurables por token.
- **Archivos previsibles:** `client/src/App.svelte`, `client/src/components/FloatingDicePanel.svelte` (nuevo), `client/src/components/TokenActionBar.svelte`, `client/src/lib/audio.ts`.
- **Dependencias reales:** Etapa 0 aprobada (`S1-D` ya entrega `/gmroll` al emisor y DM). **Bloqueo de seguridad:** Ninguno (UI cliente).
- **Riesgos:** Solapamiento de la ventana flotante con la barra superior o el zoom HUD en `850×700`; mitigar validando las 4 resoluciones y ambos temas.
- **Criterios de aceptación:** En modo flotante ninguna tirada cambia `sidebarTab` ni abre `sidebarCollapsed`; las tiradas secretas muestran insignia clara y no disparan SFX públicos en terceros.
- **Pruebas necesarias:** `npm run check`, `npm run build`, pruebas visuales en las 4 resoluciones y temas claro/oscuro.
- **Ramas pequeñas sugeridas:**
  1. `feat/floating-dice-tray-and-preferences` (`DAD-003`, `DAD-004`, `AMB-002`)
  2. `feat/token-quick-rolls-and-death-saves` (`PER-005`, `ATA-002`)

#### Subetapa 2B — Tiradas Privadas `/sr`, `/ssr` y Prompt Grupal *(Desbloqueada tras `S1-E` y `S1-F`)*
- **Prioridad:** Crítica/Alta (`DAD-001`, `ATA-001`, `INI-001`, `INI-002`, `CHT-002`).
- **Trazabilidad documental:** [Roll20](./reverse-engineering/REVERSE_ENGINEERING_ROLL20.md) (`/w`, `/sr`, `/ssr` sobre `/gmroll` ya cubierto en `S1-D`); [QuarkMat](./reverse-engineering/REVERSE_ENGINEERING_QUARKMAT.md) (`Pedir tirada` grupal).
- **Objetivo:** Completar las modalidades de tiradas privadas `/sr` y `/ssr` y la solicitud grupal de iniciativa sobre la base de RNG autoritativo (`S1-F`) y enrutamiento `/w` (`S1-E`).
- **Alcance e IDs cubiertos:**
  - **`S1-F`** (**Completado e integrado** en PR #18 `8493dcb`, tip `b6dab4a`): `rollTokenInitiative`, `handleRollSheetInitiative` y recargas (`recharge`) migrados a `server/src/dice.rs` mediante `roll_initiative` y `roll_recharge`, eliminando `Math.random()` en `App.svelte`, con redacción de iniciativa `rivals` para jugadores.
  - Pendiente (`INI-002`, `CHT-002` `/sr` y `/ssr`): solicitud grupal de tirada/iniciativa (`Pedir tirada`), modalidades `/sr` y `/ssr`, y migración opcional de `handleShortRest`/`rollDeathSave` en `CharacterSheetModal.svelte`.
- **Archivos previsibles:** `server/src/dice.rs`, `server/src/ws.rs`, `server/src/protocol.rs`, `client/src/App.svelte`.
- **Dependencias reales:** Subetapa 2A + `S1-D` (completado) + `S1-E` (completado) + `S1-F` (**Completado e integrado en `main`**). **Bloqueo de seguridad:** Ninguno pendiente en Hito S1.
- **Riesgos:** Fuga de tiradas `/sr`/`/ssr` por broadcast erróneo; mitigar replicando el patrón de pruebas reales WS de `s1d_secret_dice.rs` y `s1e_validation.rs`.
- **Criterios de aceptación:** `/w`, `/gmroll`, `/sr` y `/ssr` entregan únicamente a los destinatarios autorizados; todas las tiradas de juego pasan por `dice.rs`.
- **Pruebas necesarias:** `cargo test` con suite de integración WS para `/sr` y `/ssr`; `npm run check`.
- **Ramas pequeñas sugeridas:**
  1. `security/s1-f-authoritative-rng` (`DAD-001`, `ATA-001`, `INI-001`) — **Completada y fusionada (PR #18)**
  2. `feat/group-initiative-prompt-and-secret-roll-modes` (`INI-002`, `CHT-002` `/sr` y `/ssr`)

---

### Etapa 3 — Resolución Automática de Combate y Daño desde Chat *(Desbloqueada tras `S1-E` y `S1-F`; requiere 1B y 2B)*
- **Prioridad:** Alta (`CON-002`, `CON-003`, `EFE-002`, `EFE-003`, `TAT-*`, `TSA-*`, `COM-*`).
- **Trazabilidad documental:** [Nivel20](./reverse-engineering/REVERSE_ENGINEERING_NIVEL20.md) (botón `"Aplicar X como daño o curación"` en tarjetas de `tracking_log`) + Anexo A.
- **Objetivo:** Permitir seleccionar objetivos o áreas AoE, resolver ataques/salvaciones en servidor sin confundir tipos de resolución y aplicar o revertir daño directamente desde tarjetas de tirada/combate.
- **Alcance e IDs cubiertos:**
  - `CON-002`, `EFE-002`: normalizar claves (`STR..CHA`), añadir `resolution_type: 'attack' | 'save' | 'auto'`, `damage_type`, `half_on_save`, `upcast_formula`, `applied_condition` y defensas (`damage_resistances`, `damage_vulnerabilities`, `damage_immunities`, `condition_immunities`).
  - `COM-001`, `COM-002`: selector de objetivos individuales y captura AoE en 2D/3D conectado a `MED-004`.
  - `TAT-001`, `TAT-002`, `TSA-001`, `COM-003`, `EFE-003`, `CON-003`: motor `server/src/combat.rs` apoyado en `dice.rs` (`S1-F`) y validado en servidor (`S1-E`), botón `"Aplicar daño/curación"` en tarjeta del chat con absorción por `temp_hp`, chequeo de concentración y snapshot reversible por el DM.
- **Archivos previsibles:** `server/src/combat.rs` (nuevo), `server/src/protocol.rs`, `server/src/ws.rs`, `client/src/lib/dnd5e.ts`, `client/src/lib/fiveEToolsImport.ts`, `client/src/App.svelte`.
- **Dependencias reales:** Subetapa 1B + Subetapa 2B + `S1-E` (completado) + `S1-F` (completado). **Bloqueo de seguridad:** Ninguno pendiente en Hito S1.
- **Riesgos:** Complejidad de reglas 5e o condiciones de carrera en PV; mitigar serializando mutaciones de PV en servidor y ofreciendo confirmación DM en casos ambiguos + reversión por snapshot.
- **Criterios de aceptación:** Ningún ataque se resuelve como salvación ni viceversa; todas las tiradas y deducciones de PV ocurren en servidor; el DM revierte un lote completo restaurando PV y condiciones previas.
- **Pruebas necesarias:** `cargo test` (críticos, mitad por salvación, resistencias/inmunidades/vulnerabilidades, reversión) y `npm run check`.
- **Ramas pequeñas sugeridas:**
  1. `feat/combat-schema-normalization-and-defenses` (`CON-002`, `EFE-002`)
  2. `feat/board-targeting-and-aoe-capture` (`COM-001`, `COM-002`)
  3. `feat/server-combat-resolution-and-chat-damage` (`TAT-001`, `TAT-002`, `TSA-001`, `COM-003`, `EFE-003`, `CON-003`)

---

### Etapa 4 — Editor de Mapas 2D *(Módulo Central Separado)*

#### Subetapa 4A — Lienzo del Editor, Herramientas Locales y Exportación Cliente *(Paralela tras 1A)*
- **Prioridad:** Media (`MAP-001`, `MAP-003`–`MAP-006`, `MAP-009` export, `TER-*`, `EDI-*`, `PAR-004`, `OBJ-001`, `OBJ-002`).
- **Trazabilidad documental:** [Dungeondraft](./reverse-engineering/REVERSE_ENGINEERING_DUNGEONDRAFT.md) (flujo suelo→muros→luz, *smart tiling*, `ScatterTool`, prefabs, `.dd2vtt`); [Nimblehold](./reverse-engineering/REVERSE_ENGINEERING_CROSSHEAD.md) (laderas, ríos/cascadas, edificios, recoloreado modular — `ANUNCIADA`); [QuarkMat](./reverse-engineering/REVERSE_ENGINEERING_QUARKMAT.md) (presets, undo/redo, `.qmtable.json`).
- **Objetivo:** Construir el espacio de trabajo desacoplado `MapEditor.svelte` con herramientas de autoría 2D, historial undo/redo y exportación cliente sin depender de servidores hasta la publicación.
- **Alcance e IDs cubiertos:** `MAP-001`, `MAP-004`, `MAP-005`, `MAP-006`, `TER-001`–`TER-004`, `EDI-001`–`EDI-003`, `PAR-004`, `OBJ-001`, `OBJ-002`, `DIB-002`, y exportadores cliente (`MAP-003` PNG/JSON/`.dd2vtt` y `MAP-009` mesa JSON).
- **Archivos previsibles:** `client/src/editor/MapEditor.svelte`, `client/src/lib/history.ts`, `client/src/lib/uvttExport.ts`.
- **Dependencias reales:** Subetapa 1A (`geometry.ts`, `PAR-*`). **Bloqueo de seguridad:** Ninguno para edición y exportación local.
- **Riesgos:** Peso de proyectos grandes en memoria; mitigar con capas serializables compactas e historial acotado (`≥50` pasos).
- **Criterios de aceptación:** Crear mapa con terreno, agua, camino, habitación con muros automáticos, puertas y muebles; deshacer/rehacer 50 pasos; exportar e reimportar `.dd2vtt` sin pérdida de rejilla ni paredes.
- **Pruebas necesarias:** `npm run check`, `npm run build`, pruebas unitarias de `history.ts` y test de ida y vuelta `.dd2vtt`.
- **Ramas pequeñas sugeridas:**
  1. `feat/map-editor-shell-history-and-layers` (`MAP-001`, `MAP-006`, `DIB-002`)
  2. `feat/map-editor-terrain-water-and-paths` (`TER-001`–`TER-004`)
  3. `feat/map-editor-rooms-walls-and-portals` (`EDI-001`–`EDI-003`, `PAR-004`)
  4. `feat/map-editor-objects-prefabs-and-export` (`MAP-003`–`MAP-005`, `MAP-009` export, `OBJ-001`, `OBJ-002`)

#### Subetapa 4B — Guardado Validado, Escenas Reutilizables y Bibliotecas de Assets *(BLOQUEADA por `S1-E` y `S3`)*
- **Prioridad:** Media (`MAP-002`, `MAP-007`, `MAP-008`, `MAP-009` import, `GAL-001`, `GAL-003`).
- **Objetivo:** Conectar el editor con SQLite/escenas activas (`S1-E`) y habilitar subida/búsqueda segura de paquetes de recursos e importación de mesas (`S3`).
- **Dependencias reales:** Subetapa 4A + **`S1-E`** (guardado y publicación autorizada/validada de escenas) + **`S3`** (validación MIME/URL y subida binaria multipart para `GAL-001`/`GAL-003`/`MAP-009` import).
- **Criterios de aceptación:** Publicar un mapa del editor crea/actualiza escena autorizada en 2D/3D; subida e importación de assets rechazan URLs/MIME inseguros en servidor.
- **Pruebas necesarias:** `cargo test` (validación payload y MIME/URL en servidor), `npm run check`.
- **Ramas pequeñas sugeridas:**
  1. `feat/map-editor-server-publish-and-autosave` (`MAP-002`, `MAP-007`, `MAP-008`) — requiere `S1-E`
  2. `feat/secure-asset-uploads-and-library` (`GAL-001`, `GAL-003`, `MAP-009` import) — requiere `S3`

---

### Etapa 5 — Escenarios Avanzados: Iluminación, Visibilidad y Niebla Autoritativa *(BLOQUEADA por `S2`; `ILU-003`/`AMB-001` por `S1-E`)*
- **Prioridad:** Alta para visibilidad/niebla (`SEG-004` S2, `FOG-002`, `ILU-002`, `VIS-002`, `VIS-004`); Media para `CAP-004` y `ILU-003`; Baja para `AMB-003`.
- **Trazabilidad documental:** [Roll20](./reverse-engineering/REVERSE_ENGINEERING_ROLL20.md) (*Bright/Low Light*, *Night Vision*, *Secret* doors, *Party Toolbox*, *Foreground*); [QuarkMat](./reverse-engineering/REVERSE_ENGINEERING_QUARKMAT.md) (`Ver como jugador`, ocultación total en DOM jugador); [Crosshead](./reverse-engineering/REVERSE_ENGINEERING_CROSSHEAD.md) (assets animados 3–5 s).
- **Objetivo:** Blindar en servidor la visibilidad por rol y línea de visión, diferenciando iluminación brillante/tenue y visión en oscuridad.
- **Alcance e IDs cubiertos:**
  - **`S2`** (`SEG-004` alcance S2, `FOG-002`, `CAP-001`, `TOK-004`, `OBJ-003`, `CHT-004`, `PAR-002` puertas `Secret`, `VIS-004` «Ver como jugador» real, `EDI-002` ocultación de techos).
  - `ILU-002`, `VIS-001`, `VIS-002`: luz brillante vs tenue y `darkvision_ft` en escala de grises.
  - `CAP-004`: *Party Toolbox* para mover o dividir el grupo entre escenas (sobre `S1-B`/`S1-C` ya completados).
  - `ILU-003`, `AMB-001`: consolidar `AmbientSettings` eliminando campos legados `weather`/`ambient_light` (validación `S1-E`).
  - `AMB-003`: fondos/assets animados *(sujeto a decisión de diseño y validación `S3`)*.
- **Archivos previsibles:** `server/src/ws.rs`, `server/src/state.rs`, `client/src/board/VttBoard.svelte`, `client/src/board/VttBoard3D.svelte`, `client/src/components/AmbiencePanel.svelte`.
- **Dependencias reales:** Subetapa 1B + **`S2`** (visibilidad/filtrado); `S1-E` para `ILU-003`/`AMB-001`; `S3` para `AMB-003`.
- **Riesgos:** Latencia al recalcular polígonos de visibilidad por jugador en servidor; mitigar cacheando geometría de muros y recalculando solo al mover tokens o abrir puertas.
- **Criterios de aceptación:** Un jugador inspeccionando red/DOM nunca recibe tokens en capa `gm`, `hide_name` reales, pines/handouts ocultos, puertas secretas ni enemigos tras muros/niebla; «Ver como jugador» refleja exactamente la vista autoritativa.
- **Pruebas necesarias:** `cargo test` (integración WS multi-rol para `S2`), `npm run check`, pruebas visuales 2D/3D de luz brillante/tenue y Darkvision.
- **Ramas pequeñas sugeridas:**
  1. `security/s2-server-scene-and-fog-filtering` (`SEG-004` S2, `FOG-002`, `TOK-004`, `OBJ-003`, `CHT-004`, `VIS-004`)
  2. `feat/bright-dim-light-and-darkvision` (`ILU-002`, `VIS-001`, `VIS-002`, `EDI-002`)
  3. `feat/party-toolbox-and-ambience-consolidation` (`CAP-004`, `ILU-003`, `AMB-001`)
  4. `feat/animated-maps-and-assets` (`AMB-003`, tras decisión y `S3`)

---

### Etapa 6 — Construcción y Experiencia 3D Avanzada
- **Prioridad:** Alta para niebla 3D (`B3D-004`, tras `S2`); Media/Baja para `B3D-005`, `B3D-006`, `BES-003`.
- **Trazabilidad documental:** [QuarkMat](./reverse-engineering/REVERSE_ENGINEERING_QUARKMAT.md) (niebla 3D en vivo, terrenos con relieve); [Nimblehold](./reverse-engineering/REVERSE_ENGINEERING_CROSSHEAD.md) (`ANUNCIADA` elevaciones/edificios). *(Nota: `B3D-007` Terreno IA queda `descartado`.)*
- **Objetivo:** Completar la niebla real 3D con recorte por paredes y representar elevaciones, edificios multinivel y modelos externos validados.
- **Alcance e IDs cubiertos:** `B3D-004` (niebla real 3D + recorte por paredes sobre `S2`), `B3D-006` + `VIS-003` (elevaciones, laderas y edificios multinivel desde Etapa 4), `B3D-005` (cargador `.glb`/`.gltf` validado tras `S3`), y unificación `MonsterTemplate.model_id` + `AssetsPropsModal`/`SceneryGalleryModal` (`BES-003`, `GAL-002`, `TOK-003` orientación 2D/peana).
- **Archivos previsibles:** `client/src/board/VttBoard3D.svelte`, `client/src/lib/models3d/*`, `client/src/components/SceneryGalleryModal.svelte`, `client/src/components/AssetsPropsModal.svelte`.
- **Dependencias reales:** Etapas 1A, 4B y 5; **`S2`** (para `B3D-004`); **`S3`** (para `B3D-005`).
- **Riesgos:** Fugas de memoria WebGL o caída de FPS en GPU integradas; mitigar con caché/disposal estricto de geometrías y presets `UX-004`.
- **Criterios de aceptación:** Cambiar 2D ↔ 3D conserva selección, herramientas, puertas, niebla autoritativa y objetivos sin fugas WebGL; modelos `.glb` respetan límites de tamaño/MIME (`S3`).
- **Pruebas necesarias:** `npm run check`, `npm run build`, pruebas de estrés de memoria WebGL y regresión 2D/3D en las 4 resoluciones.
- **Ramas pequeñas sugeridas:**
  1. `feat/3d-fog-walls-and-scenery-unification` (`B3D-004`, `BES-003`, `TOK-003`) — requiere `S2`
  2. `feat/3d-terrain-elevation-buildings-and-gltf` (`B3D-005`, `B3D-006`, `VIS-003`) — requiere Etapa 4 y `S3`

---

### Etapa 7 — Integración General, Rendimiento y Auditoría Final
- **Prioridad:** Media/Alta (`UX-002`, `UX-003`, `SYN-001`–`SYN-003`, `CMP-001`, `CMP-002`, `BES-001`, `BES-002`).
- **Objetivo:** Consolidar modularidad, SQLite asíncrono, resincronización WS, compendio/bestiario y cobertura integral antes de cerrar versión estable.
- **Alcance e IDs cubiertos:**
  - `UX-002`: modularizar `server/src/ws.rs` y `client/src/App.svelte`.
  - `SYN-001`, `UX-003`: tabla de versión de esquema, `spawn_blocking`/worker SQLite, manejo real de errores (`let _ = ...`), accesibilidad (teclado/ARIA/contraste).
  - `SYN-002`, `SYN-003`: resincronización tras `RecvError::Lagged`, desalojo de salas inactivas, URLs de audio validadas (`S3`).
  - `BES-001`, `BES-002`, `CMP-001`, `CMP-002`, `PER-004`: corregir IDs duplicados `"srd-wolf"`/`"srd-bugbear"` en `bestiary.rs`, unificar `CR_XP_MAP`, completar categorías `class`/`race` en `compendium.rs`, añadir script `test` en `client/package.json` y pruebas para `pdfSheetImporter.ts`.
- **Dependencias reales:** Etapas 3 y 6 + cierre completo de `S1-E`, `S1-F`, `S2` y `S3`.
- **Riesgos:** Regresiones al dividir archivos monolíticos (`ws.rs`, `App.svelte`); mitigar ejecutando toda la batería de integración WS/REST y E2E tras cada extracción.
- **Criterios de aceptación:** `npm run check`, `npm run build`, pruebas cliente y `cargo test` ampliados pasan al 100%; auditoría final de seguridad, accesibilidad y rendimiento sin hallazgos críticos.
- **Pruebas necesarias:** Suite completa `cargo test`, pruebas cliente, auditoría ARIA/contraste y regresión 2D/3D en las 4 resoluciones.
- **Ramas pequeñas sugeridas:**
  1. `refactor/server-modules-and-async-sqlite` (`UX-002`, `SYN-001`, `UX-003`)
  2. `feat/ws-resync-and-compendium-fixes` (`SYN-002`, `BES-001`, `BES-002`, `CMP-001`, `CMP-002`, `PER-004`)
  3. `test/e2e-accessibility-and-performance-audit` (auditoría integral final)

---

## 3. Línea de Trabajo Independiente: Seguridad Paralela *(Base `main` `0676318`)*

| Hito | Estado real | Qué cubre / desbloquea | Qué permanece bloqueado mientras siga pendiente |
|---|---|---|---|
| **S1-A — Identidad y sesiones** | **Completado** (PR #11 `067b224`) | Argon2id, tokens firmados (`auth.rs`), invitaciones, rate limiter (`s1a_auth.rs`). | — |
| **S1-B — Autorización REST y WS** | **Completado** (`f95669c`) | Authz DM/propietario en REST y WS, propiedad de tokens, transacciones (`s1b_authz.rs`). | — |
| **S1-C — Aislamiento y privacidad DM** | **Completado** (PR #13 `a0a8fa8`) | Aislamiento `room_id`, broadcasts y `private_notes` proyectados (`s1c_isolation.rs`). | — |
| **S1-D — Tiradas secretas `/gmroll`** | **Completado** (PR #14 `4f2c1d1`) | Entrega exclusiva de `/gmroll` al emisor y DM autenticado (`s1d_secret_dice.rs`). | — |
| **S1-E — Validación de entradas/acciones en servidor** | **Completado** (PR #17 `d9d8f66`) | `deserialize_double_option` (`UpdateToken`), finitud/rangos REST/WS (`server/src/validation.rs`), economía (`BuyShopItem`/`GrantLoot`), aritmética segura (`GroupHpAdjust`), colisiones muro/puerta en servidor y susurros `/w` (`s1e_validation.rs`). | — |
| **S1-F — RNG autoritativo del servidor** | **Completado e integrado** (PR #18 `8493dcb`, tip `b6dab4a`) | RNG CSPRNG en servidor (`dice.rs`, `AppState.rng`) para iniciativa (`roll_initiative`), iniciativa atómica de patrulla (`save_tokens_in_scene`), recargas (`roll_recharge` con guardas de concurrencia), ataque/daño vía `roll_dice` y privacidad de iniciativa `rivals` en chat y `project_token_for_player()`; elimina `Math.random()` de `App.svelte` (`s1f_authoritative_rng.rs`). | — |
| **Hito S1 global** | **Completado e integrado en `main`** | Cierre integral del primer bloque de seguridad en servidor (`S1-A..S1-F`). | — |
| **S2-A — Proyección autoritativa de visibilidad espacial** | **Completado e integrado** (PR #20 `9449038`) | Módulo `server/src/visibility.rs` (`filter_for_player`, `filter_broadcast_for_player`, `compute_visible_token_ids_for_player`, `PlayerCombatView`, geometría pura con rango, cono `vision_angle` + `rotation`, muros/puertas cerradas, huella `size`, `FogReveal`, fail-closed ante `NaN`/`Infinity`), `SceneVisibilitySnapshot` y reconciliación incremental por conexión en `state.rs`/`ws.rs` sin filtrar posiciones, IDs, turnos ni progresión de rondas ocultas (`s2a_authoritative_visibility.rs`). | — |
| **S2-B — Memoria explorada persistente (`FOG-001`)** | **Completado e integrado** (PR #21 `0676318`, commit funcional `bc690a4`; servidor + tablero 2D, 3D diferido a `B3D-004`) | Tabla SQLite WAL `player_fog_memory` (`db.rs`), módulo geométrico puro `server/src/fog_memory.rs` (`compute_visibility_polygon`, `merge_fog_memory_shapes`, `is_point_in_fog_memory`), validación geométrica (`validation.rs`), sync incremental `FogMemoryUpdated` en `ws.rs`, restauración en `Welcome`/`SceneSwitched`, `ResetFogMemory`/`RequestFogMemory`, endpoints REST `GET`/`DELETE /api/rooms/{room_id}/scenes/{scene_id}/fog-memory` e integración 2D en `client/src/lib/fogMemory.ts` + `VttBoard.svelte` (`s2b_fog_memory.rs`, `fogMemory.test.ts`). | Pendiente integración de memoria explorada y máscara real de niebla en 3D (`B3D-004`) y resto de piezas de `S2`. |
| **Hito S2 — Visibilidad y filtrado completo de escena DM** | **Parcial** | `S2-A` (PR #20) y `S2-B` (`FOG-001` servidor + tablero 2D, PR #21 `0676318`) completados e integrados en `main`, cubriendo visibilidad espacial y memoria explorada persistida por jugador/escena; restan puertas/muros secretos (`PAR-002`), vista previa autoritativa «Ver como jugador» (`VIS-004`), luz brillante/tenue + `darkvision_ft` (`ILU-002`, `VIS-002`) y máscara 3D real (`B3D-004`). | **Etapa 5** completa y niebla 3D autoritativa (`B3D-004`) en **Etapa 6**. |
| **Hito S3 — Seguridad de recursos y archivos** | **Pendiente** | Validación espejo de URLs/MIME en servidor, endpoint multipart seguro, límites de `.glb`/medios animados y saneamiento completo de `AssetsPropsModal` / `localStorage`. | Carga/importación segura de assets y mesas en **Etapa 4B**, mapas animados (`AMB-003`), modelos `.glb` (`B3D-005`) y cierre de **Etapa 7**. |

| Área de seguridad | Estado actual | Acción pendiente | Hito límite |
|---|---|---|---|
| **Autenticación, authz REST/WS, aislamiento, `/gmroll`, validación `S1-E` y RNG `S1-F`** | **Mitigado e integrado en `main`** (`S1-A..F` hasta PR #18 `8493dcb` con suites `s1a`..`s1f`). | Mantener cobertura en nuevas mutaciones; completar UI de rollback/barreras en 1B y migrar `handleShortRest`/`rollDeathSave` de ficha si se integran en combate de Etapa 2/3. | **Completado (`Hito S1`)** |
| **RNG autoritativo de juego** | Iniciativa, patrullas, recargas y tiradas de ataque/daño operan con `dice.rs` en servidor (`S1-F`). | Integrar tiradas futuras de combate automático (Etapa 3) y flujos locales secundarios de ficha (`handleShortRest`/`rollDeathSave`) sobre `dice.rs`. | **Completado (`S1-F`)** |
| **Filtrado de escena DM y visibilidad espacial** | `S2-A` (PR #20) implementa `visibility.rs`, `PlayerCombatView` y reconciliación por conexión; `S2-B` (`FOG-001`, PR #21 `0676318`) añade persistencia SQLite WAL de memoria explorada por jugador/escena (`player_fog_memory`), deltas `FogMemoryUpdated`, endpoints REST/WS anti-IDOR y funcionamiento en tablero 2D sin filtrar tokens ocultos ni confundir `fog_reveals` con memoria. | Soportar muros/puertas `Secret` (`PAR-002`), «Ver como jugador» autoritativo (`VIS-004`), luz brillante/tenue y Darkvision (`ILU-002`/`VIS-002`) e integración de memoria explorada + máscara 3D real (`B3D-004`). | **Hito S2 (`Parcial`: `S2-A` PR #20 y `S2-B` PR #21 completados en `main`, `Hito S2` pendiente)** |
| **Seguridad de recursos y archivos** | Sin endpoint binario multipart; falta validación espejo de URLs/MIME en servidor y saneamiento puntual en `AssetsPropsModal` / `localStorage`. | Validar esquemas/tamaño/MIME en servidor y cliente antes de persistir o renderizar medios. | **Hito S3 (Pendiente)** |

---

## 4. Decisiones que Requieren Confirmación (Usuario + Revisión Técnica)

*(Ninguna de estas decisiones está aprobada ni implementada. Se conservan las 7 decisiones originales de Etapa 0 y se añaden las 5 decisiones de diseño identificadas en el PR #15.)*

1. **Política de autenticación sin PIN de DM** *(Etapa 0)*: cuando una campaña se crea sin contraseña/PIN de DM, ¿exigir código de anfitrión generado automáticamente o permitir mesa local abierta explícita?
2. **Autoridad del movimiento frente a paredes** *(Etapa 0 — `S1-E`)*: si un jugador intenta cruzar una pared cerrada, ¿bloquear y revertir en servidor por defecto (con interruptor DM "modo fantasma") o solo advertir salvo activación por escena?
3. **Umbral de confirmación en combate automático** *(Etapa 0 — Etapa 3)*: en AoE o ataques automáticos, ¿ejecutar con snapshot reversible por el DM o pausar para aprobación previa del DM?
4. **Criterio de intersección en AoE** *(Etapa 0 — `MED-004`)*: ¿usar criterio "toca casilla/centro" o intersección geométrica exacta de la huella del token configurable por escena?
5. **Almacenamiento de assets del Editor de Mapas** *(Etapa 0 — `S3`)*: ¿guardar archivos subidos en disco gestionado por servidor (`/api/uploads`) o mantener WebP/URLs optimizadas en SQLite?
6. **Alcance del soporte 3D** *(Etapa 0 — Etapa 6)*: ¿combinar catálogo procedural ligero + cargador `.glb`/`.gltf` optativo en Etapa 6 o mantener solo el catálogo procedural?
7. **Persistencia de historial de chat y macros** *(Etapa 0)*: ¿persistir últimos mensajes en SQLite (filtrando secretos) y sincronizar macros por perfil?
8. **Soporte de cuadrícula hexagonal (`B2D-004`, PR #15):** dado que afecta medición, AoE, snap y renderizado 2D/3D (observado en QuarkMat y documentado en Roll20), ¿priorizar hexágonos en Etapa 1A/4 o posponerlo tras cerrar el editor cuadrado?
9. **Sintaxis de macros rápidas (`DAD-002`, PR #15):** ¿adoptar un conjunto mínimo propio de atributos/acciones (estilo `Tiradas rápidas` 1-clic de QuarkMat) o compatibilidad parcial con referencias estilo Roll20 (`@{...}`/`%{...}`)?
10. **Acceso rápido por nick y failover de DM (`CAM-003`, PR #15):** QuarkMat permite entrar sin cuenta y promueve al jugador más antiguo si cae el GM. En Tablero D&D (`S1-A` activo), ¿mantener estrictamente el secreto/token DM o permitir un modo optativo de "sala efímera con traspaso de anfitrión"?
11. **Estrategia de mapas animados (`AMB-003`, PR #15):** frente al enfoque de Crosshead (animar assets individuales de 3–5 s para reducir peso) frente a fondos WebM/MP4 completos, ¿cuál formato priorizar tras `Hito S3`?
12. **Confirmación de descarte de terreno 3D por IA (`B3D-007`, PR #15):** confirmar mantener `B3D-007` como `descartado` por coste, privacidad y dependencia de APIs externas.

---

## 5. Reglas de Organización del Trabajo (Obligatorias para Todas las Etapas)

1. **No desarrollar varias funcionalidades grandes en una misma rama.**
2. **Usar ramas pequeñas** por tarea o grupo estrechamente relacionado (`feat/...`, `fix/...`, `security/...`, `docs/...`).
3. **Nunca trabajar directamente sobre `main`.**
4. **No fusionar PR sin autorización explícita del usuario.**
5. **Mantener compatibilidad** con las funciones ya existentes.
6. **No reemplazar módulos funcionales** sin justificarlo previamente.
7. **Agregar pruebas unitarias y funcionales** por cada cambio de lógica o protocolo.
8. **Ejecutar `npm run check`** en `client/` antes de cada commit/PR de código.
9. **Ejecutar `npm run build`** en `client/` para verificar empaquetado de producción en ramas de código.
10. **Ejecutar las pruebas pertinentes del cliente y servidor** (`node --test ...` y `cargo test`) en ramas de código.
11. **Validar en navegador** las resoluciones habituales: `1728×864`, `1280×800`, `1024×768` y `850×700`.
12. **Verificar temas claro y oscuro** en cada cambio de interfaz.
13. **Probar regresiones 2D y 3D** antes de dar por cerrada una etapa.
14. **Actualizar esta hoja de ruta** (y el catálogo maestro si cambia un estado) después de cada PR fusionado.
15. **Registrar explícitamente** qué pruebas fueron realmente ejecutadas y cuáles fueron solamente propuestas.

---

## 6. Registro de Verificación Documental

### Base heredada verificada en `main` (Etapa 0 + PRs #11, #13, #14, #15)
- En Etapa 0 (`PR #9`) se ejecutaron `npm run check`, `node --test tests/board2d.test.ts tests/security.test.ts` (16/16) y `cargo test` (1/1).
- En los PRs posteriores fusionados en `main` (`0b52361`) se incorporaron suites de integración en servidor para `S1-A` (`s1a_auth.rs`), `S1-B` (`s1b_authz.rs`), `S1-C` (`s1c_isolation.rs`) y `S1-D` (`s1d_secret_dice.rs`), más la documentación de ingeniería inversa (`PR #15`). *Nota: en esta actualización documental no se re-ejecutaron las pruebas de compilación ni la auditoría completa del código fuente.*

### Validaciones ejecutadas en `security/s1-e-server-input-validation` (PR #17)
- Servidor (`server/`): `cargo check --all-targets` (0 errores, 0 advertencias) y `cargo test` (**56/56 pasaron**: 22 unitarios incluyendo `validation::tests`, 6 `s1a_auth`, 9 `s1b_authz`, 3 `s1c_isolation`, 8 `s1d_secret_dice`, 8 `s1e_validation`); `rustfmt --edition 2024 --check` con 0 diferencias en `validation.rs` y `s1e_validation.rs` y 0 diferencias nuevas respecto a `origin/main` en los archivos modificados.
- Cliente (`client/`): `npm run check` (0 errores, 0 advertencias), `npm run build` (completado) y `node --test tests/board2d.test.ts tests/security.test.ts` (**18/18 pasaron**).
- Repositorio: `git status`, `git diff --check`, sin cambios funcionales fuera de `S1-E` ni implementación de `S1-F`/`S2`/`S3`.

### Validaciones reportadas para `security/s1-f-authoritative-rng` antes de fusionar PR #18 (tip `b6dab4a`, fusionado en `8493dcb`)
- Servidor (`server/`): `cargo check --all-targets` (0 errores, 0 advertencias) y `cargo test` (**67/67 pasaron**: 25 unitarios incluyendo `dice::tests` y `ws::tests::projection_hides_rival_initiative_while_preserving_public_initiatives`, 6 `s1a_auth`, 9 `s1b_authz`, 3 `s1c_isolation`, 8 `s1d_secret_dice`, 8 `s1e_validation`, 8 `s1f_authoritative_rng`).
- Formato Rust: `rustfmt --edition 2024 --check` verificado sobre `tests/s1f_authoritative_rng.rs` (0 diferencias); `src/ws.rs` conservó únicamente deuda de formato heredada previa en líneas ajenas a `S1-F`.
- Cliente (`client/`): `npm run check` (0 errores, 0 advertencias), `npm run build` (completado) y `node --test tests/board2d.test.ts tests/security.test.ts` (**18/18 pasaron**).
- Repositorio: `git diff --check` limpio, auditoría de `Math.random()` en `client/src` ejecutada y clasificada, sin cambios fuera de `S1-F`.

### Sincronización documental post-fusión (`docs/sync-s1-completion-state`)
- En esta rama documental únicamente se actualizaron `docs/MASTER_FEATURE_CATALOG.md` y `docs/PHASE_ROADMAP.md` para reflejar el merge de PR #18 (`8493dcb5b4e60d5b1c114a0259e644119a4157fa`), sin modificar código funcional ni re-ejecutar compilaciones de servidor/cliente; verificado `git diff --check` y consistencia cruzada entre documentos.

### Validaciones ejecutadas en `security/s2-a-authoritative-visibility-projection` (`S2-A`, fusionado en PR #20 `9449038`)
- Servidor (`server/`): `cargo check --all-targets` (0 errores, 0 advertencias) y `cargo test` (**81/81 pasaron**: 25 unitarios, 6 `s1a_auth`, 9 `s1b_authz`, 3 `s1c_isolation`, 8 `s1d_secret_dice`, 8 `s1e_validation`, 8 `s1f_authoritative_rng`, **14 `s2a_authoritative_visibility`** — 5 unitarios de geometría/proyección y 9 suites WebSocket+SQLite cubriendo los 18 casos obligatorios, supresión de turnos/rondas ocultas y endurecimiento del camino `TurnUpdated` sin snapshot + reconexión).
- Formato Rust: `rustfmt --edition 2024 --check src/visibility.rs tests/s2a_authoritative_visibility.rs` con **0 diferencias**; `cargo fmt --check` conserva únicamente deuda heredada previa en archivos existentes (`auth.rs`, `compendium.rs`, `db.rs`, `ws.rs`, `s1c_isolation.rs`).
- Cliente (`client/`): `npm run check` (0 errores, 0 advertencias), `npm run build` (completado) y `node --test tests/board2d.test.ts tests/security.test.ts` (**18/18 pasaron**).
- Regresión funcional en navegador real (`http://127.0.0.1:3000`): verificadas vistas **2D y 3D** como **DM y Jugador**, con niebla desactivada y activada, muro sólido bloqueante, movimiento y alternancia de niebla en tiempo real, confirmando **0 errores de consola** y ausencia completa del token rival oculto en el DOM/sidebar (`Personajes`/`Combate`) y tableros 2D/3D del jugador.

### Validaciones reportadas para `security/s2-b-fog-memory-persistence` (`S2-B` / `FOG-001`, PR #21 fusionado en `0676318`, ejecutadas sobre el commit funcional `bc690a4`)
- *Nota de trazabilidad:* las siguientes verificaciones fueron reportadas y ejecutadas sobre el commit funcional `bc690a4` antes del merge `0676318` (no fueron re-ejecutadas después del merge).
- Servidor (`server/`): `cargo check --all-targets` (**0 errores, 0 advertencias**) y `cargo test` (**105/105 pasaron**: 41 unitarios —incluyendo 15 en `fog_memory::tests` para predicados geométricos exactos sin tolerancias, muros largos en 360°/cono, deduplicación exacta sin colapsar vértices cercanos, concavidades `< 1e-9`, salientes, demostración exacta de propiedad de subconjunto, falla cerrada y rendimiento con 500 muros, más 1 en `validation::tests`—, 6 `s1a_auth`, 9 `s1b_authz`, 3 `s1c_isolation`, 8 `s1d_secret_dice`, 8 `s1e_validation`, 8 `s1f_authoritative_rng`, 14 `s2a_authoritative_visibility`, **8 `s2b_fog_memory`** con SQLite WAL real, servidor Axum/WS y REST cubriendo desconexión, reconexión, reinicio completo de servidor, aislamiento entre dos jugadores, cambio/clonado/borrado de escenas, IDOR, aislamiento entre campañas, permisos DM de reinicio, niebla desactivada, muros largos en 360°/cono/ventana, obstáculos densos ≤256 vértices, deltas incrementales, reconexión sin token/tras reset y validación geométrica).
- Formato Rust: `rustfmt --edition 2024 --check src/fog_memory.rs tests/s2b_fog_memory.rs` (y `src/visibility.rs`, `src/validation.rs`) con **0 diferencias**; `protocol.rs`, `state.rs`, `db.rs`, `ws.rs` y `lib.rs` conservan únicamente deuda de formato previa en líneas ajenas a `S2-B`.
- Cliente (`client/`): `npm run check` (**0 errores, 0 advertencias**), `npm run build` (**completado en 12.63 s**) y `node --test tests/board2d.test.ts tests/security.test.ts tests/fogMemory.test.ts` (**22/22 pasaron**: 7 `board2d`, 4 `fogMemory`, 11 `security`).
- Verificación visual en vivo en navegador (`http://127.0.0.1:3000`, vista **2D** con **1 DM + Jugador 1 + Jugador 2** simultáneos): comprobados niebla desactivada, activación con `Memoria de exploración`, recorte de visión por muro sólido, ausencia total del token rival oculto en DOM/tablero/sidebar, penumbra explorada tras mover al Jugador 1, aislamiento frente a Jugador 2, persistencia y restauración automática de memoria tras reconexión y reinicio del servidor, `"Limpiar memoria explorada"` y `"Cubrir todo de nuevo"` desde DM, con **0 errores de consola** (integración de memoria explorada y máscara real de niebla en 3D en `VttBoard3D.svelte` pendiente de `B3D-004`).

### Sincronización documental post-fusión (`docs/sync-s2-b-completion-state`, PR #22 `301a2ce`)
- En esta rama documental únicamente se actualizaron `docs/MASTER_FEATURE_CATALOG.md` y `docs/PHASE_ROADMAP.md` para reflejar el merge de PR #21 (`067631865d54fbdd854674aac99c812b621a7b2a`, commit funcional `bc690a4`), sin modificar código funcional ni re-ejecutar compilaciones o pruebas de servidor/cliente; verificado `git diff --check` y consistencia cruzada entre documentos.

### Validaciones ejecutadas en `security/s2-c-par-002-secret-doors` (`PAR-002`, PR #23 abierto pendiente de fusión)
- Servidor (`server/`): `cargo check --all-targets` (**0 errores, 0 advertencias**) y `cargo test` (**112/112 pasaron**: 42 unitarios —incluyendo `validation::tests::normalize_wall_state_enforces_invariants_and_secret_blocks_movement`—, 6 `s1a_auth`, 9 `s1b_authz`, 3 `s1c_isolation`, 8 `s1d_secret_dice`, 8 `s1e_validation`, 8 `s1f_authoritative_rng`, 14 `s2a_authoritative_visibility`, 8 `s2b_fog_memory`, **6 `s2c_par002_secret_doors`** cubriendo Grupos A–H: privacidad inicial, silencio incremental sin canal lateral `FogMemoryUpdated`, revelación, re-ocultamiento con `wall_removed` sin coordenadas + `token_removed`, intentos de manipulación, persistencia tras reinicio, regresión y `SceneSwitched`/`clone_scene`/`import_uvtt`).
- Formato Rust: `rustfmt --edition 2024 --check src/validation.rs src/visibility.rs tests/s2c_par002_secret_doors.rs` con **0 diferencias** (`cargo fmt --check` conserva únicamente deuda previa en archivos existentes).
- Cliente (`client/`): `npm run check` (**0 errores, 0 advertencias**), `npm run build` (**completado en 7.34 s**) y `node --test tests/board2d.test.ts tests/security.test.ts tests/fogMemory.test.ts` (**22/22 pasaron**).
- Revisión visual en vivo en navegador (`http://127.0.0.1:3017`, vistas **2D y 3D** con **1 DM + Jugador 1 + Jugador 2** simultáneos, campaña `Mesa PAR02 QA` con 1 muro sólido, 1 puerta normal y 2 puertas secretas): comprobados bloqueo de puerta `locked` sin spam de `auth_error` en jugador, apertura/cierre tras desbloquear, revelación y re-ocultamiento en tiempo real tanto en 2D como en 3D sin recargar, ausencia total de `.door-admin-list` y puertas secretas ocultas en DOM/red de ambos jugadores, reconexión vía `sessionStorage` y persistencia intacta tras reinicio completo de `vtt-server.exe` sobre la misma base SQLite WAL, con **0 errores de consola** y **0 errores HTTP**.
