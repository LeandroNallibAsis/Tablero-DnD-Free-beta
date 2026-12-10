# Hoja de Ruta de Desarrollo por Fases — Tablero D&D

> **Repositorio:** `LeandroNallibAsis/Tablero-DnD-Free-beta`<br>
> **Rama base:** `main` (`ac683ce7543d6674ab55906dd2d75420f9e91340`, con PR #7, PR #8 y PR #9 fusionados)<br>
> **Documento hermano:** [MASTER_FEATURE_CATALOG.md](./MASTER_FEATURE_CATALOG.md)<br>
> **Estado de ejecución:** Etapa 0 **aprobada y fusionada** en `main` mediante PR #9 (`ac683ce7543d6674ab55906dd2d75420f9e91340`). Los hitos de seguridad **S1, S2 y S3 continúan pendientes**; las subetapas 1B, 2B, Etapa 3, Etapa 5 y el guardado seguro de Etapa 4 permanecen bloqueados hasta cerrar sus hitos correspondientes.

---

## 1. Mapa de Dependencias entre Etapas y Línea Paralela de Seguridad

> **Regla de bloqueo real:** Los hitos de Seguridad Paralela (**Hito S1**, **Hito S2** y **Hito S3**) **continúan pendientes** y actúan como compuertas reales. Ninguna etapa o subetapa que requiera identidad autenticada, permisos DM/jugador o mutaciones autoritativas en servidor puede ejecutarse ni darse por completada antes de cerrar su hito correspondiente.

```mermaid
flowchart TD
    E0["Etapa 0: Documentación y auditoría (Aprobada)"] --> E1A["Etapa 1A: Geometría, medición y UX 2D (paralela)"]
    E0 --> E2A["Etapa 2A: UI flotante de dados, preferencias, historial y SFX"]
    E0 --> SP["Seguridad paralela (REST, WS, aislamiento, secretos DM)"]

    SP -->|"Hito S1 (Pendiente): Auth, authz REST/WS, salas, sender, private_notes y /gmroll"| S1{"Hito S1 (Pendiente)"}
    SP -->|"Hito S2 (Pendiente): Filtrado de escena DM y visibilidad autoritativa"| S2{"Hito S2 (Pendiente)"}
    SP -->|"Hito S3 (Pendiente): Seguridad de recursos y archivos"| S3{"Hito S3 (Pendiente)"}

    E1A --> E1B["Etapa 1B: Movimiento autoritativo en servidor"]
    S1 -.->|"Bloquea"| E1B

    E2A --> E2B["Etapa 2B: Tiradas secretas al DM y RNG servidor"]
    S1 -.->|"Bloquea"| E2B

    E1B --> E3["Etapa 3: Resolución automática de combate"]
    E2B --> E3
    S1 -.->|"Bloquea"| E3

    E1A --> E4["Etapa 4: Editor de mapas 2D (módulo separado)"]
    S1 -.->|"Bloquea guardado/publicación segura en servidor"| E4

    E4 --> E5["Etapa 5: Escenarios avanzados (luz, sombras, niebla)"]
    S2 -.->|"Bloquea"| E5

    E1B --> E6["Etapa 6: Construcción y experiencia 3D"]
    E4 --> E6
    E5 --> E6

    E3 --> E7["Etapa 7: Integración general y auditoría final"]
    E6 --> E7
    S3 -.->|"Bloquea"| E7
```

---

## 2. Etapas de Desarrollo Ordenadas

### Etapa 0 — Documentación y Auditoría *(Aprobada y fusionada — PR #9)*
- **Objetivo:** Establecer la línea base verificada del código real, el inventario completo de 35 módulos, la deuda técnica, las dependencias y los criterios de aceptación.
- **Entregables:**
  - [MASTER_FEATURE_CATALOG.md](./MASTER_FEATURE_CATALOG.md) (35 módulos + Anexos 3A, 3B y 4).
  - [PHASE_ROADMAP.md](./PHASE_ROADMAP.md) (Etapas 0–7 + Seguridad paralela + Reglas de trabajo).
- **Auditoría ejecutada y deuda técnica registrada:**
  - Validado `npm run check` (0 errores/advertencias), `node --test tests/board2d.test.ts tests/security.test.ts` (16/16 pasan) y `cargo test` (1/1 pasa).
  - Documentadas las 6 duplicidades/inconsistencias (`VttBoard` vs `VttBoard3D`, `weather` legado vs `ambience`, `AssetsPropsModal` vs `SceneryGalleryModal`, `MonsterTemplate` sin `model_id`, `handleQuickRoll` vs `handleRollFormula`, `CR_XP_MAP` duplicado y `"srd-wolf"`/`"srd-bugbear"` repetidos en `bestiary.rs`).
  - Documentadas las vulnerabilidades críticas en `server/src/ws.rs`, `main.rs`, `db.rs` y `protocol.rs` (`Option<Option<T>>`).
- **Criterios de aceptación (cumplidos):** Ambos documentos revisados y aprobados por el usuario y ChatGPT, fusionados en `main` mediante squash merge en el PR #9 (`ac683ce7543d6674ab55906dd2d75420f9e91340`) sin modificar código funcional. Los hitos de seguridad S1, S2 y S3 continúan pendientes.

---

### Etapa 1 — Movimiento Táctico y Medición 2D *(Dividida en 1A y 1B por dependencias de seguridad)*
- **Objetivo:** Separar el trabajo puro de geometría, medición e interfaz táctica (ejecutable en paralelo sin introducir confianza ciega en el cliente) de la validación autoritativa de movimientos en el servidor (bloqueada hasta cerrar **Hito S1**).
- **IDs del catálogo cubiertos:** `MOV-001` a `MOV-006`, `MED-001` a `MED-004`, `B2D-003`, `B2D-004`, `PAR-001` a `PAR-003`.

#### Subetapa 1A — Geometría, medición y UX visual de movimiento 2D *(Habilitada tras Etapa 0, sin bloqueo S1)*
- **Alcance técnico:**
  - Módulo puro de geometría táctica (`client/src/lib/geometry.ts`) para reglas de cuadrícula configurables (`dnd5e`, `euclidean`, `manhattan`, `free`) y preparación de cuadrícula hexagonal (`B2D-004`).
  - Medición multi-segmento y recorridos por puntos de paso (*waypoints*) mostrando consumo frente a `sheet.speed` (`MOV-004`).
  - Estela visual e interpolación suave (tween/lerp) en renderizado cliente (`MOV-005`) sin modificar reglas de permisos.
  - Detección geométrica pura de tokens dentro de áreas de efecto (`MED-004`: círculo, cono, cubo, línea) para reutilización en Etapa 3.
  - Pruebas unitarias de geometría, cálculo diagonal, waypoints, intersección AoE y cancelación con `Escape`.
- **Rama pequeña sugerida:** `feat/tactical-geometry-and-waypoints`, `feat/aoe-token-intersection`.
- **Dependencias:** Etapa 0 aprobada. *(No habilita ni da por cerrada la seguridad del movimiento en servidor.)*

#### Subetapa 1B — Movimiento autoritativo en servidor y rechazo de movimientos ilegales *(BLOQUEADA por Hito S1 — Pendiente)*
- **Alcance técnico:**
  - Validación autoritativa en servidor de `move_token`, `move_tokens` y movimiento por teclado (`MOV-001`, `MOV-002`, `MOV-006`): identidad autenticada, propiedad del token o rol DM, bloqueo de capa y finitud de coordenadas (`NaN`/`Infinity`).
  - Integración autoritativa con obstáculos, paredes, ventanas y puertas cerradas (`MOV-003`, `PAR-001`–`PAR-003`), considerando tamaño de token (`size > 1`).
  - Protocolo de rechazo (`move_rejected`) con reversión limpia en el cliente y pruebas de sincronización y rechazo de movimientos ilegales.
- **Rama pequeña sugerida:** `feat/movement-restrictions-and-server-validation`.
- **Dependencias:** **Subetapa 1A** + **Hito S1 (Pendiente)** (`ADM-001`, `ADM-002`, `SEG-002`, `SEG-003`).
- **Riesgos:** Desincronización entre posición optimista del cliente y rechazo del servidor por pared/capa bloqueada; se mitiga revirtiendo la vista local ante rechazo `move_rejected` y cubriendo con pruebas de integración.
- **Criterios de aceptación (Etapa 1 completa):** Cero regresiones en `VttBoard.svelte`, `Escape` cancela sin emitir WS, medición coincide con `diagonal_rule`, y el servidor rechaza y revierte movimientos ilegales o no autorizados de jugadores.

---

### Etapa 2 — Experiencia de Dados *(Dividida en 2A y 2B por dependencias de seguridad)*
- **Objetivo:** Hacer configurable la visualización de tiradas sin interrumpir el flujo táctico ni forzar cambios de pestaña, separando las mejoras de interfaz local de las garantías de privacidad/RNG en servidor.
- **IDs del catálogo cubiertos:** `DAD-001` a `DAD-004`, `CHT-002`, `UX-001`.

#### Subetapa 2A — Interfaz flotante, preferencias, historial, animaciones y sonidos *(Habilitada tras Etapa 0, sin bloqueo S1)*
- **Alcance técnico:**
  - Unificar el flujo de presentación de `handleQuickRoll()` (`App.svelte:906-916`) y `handleRollFormula()` (`App.svelte:1534-1542`) respetando la preferencia del usuario.
  - Implementar selector individual por jugador y DM: **modo dentro del chat**, **ventana flotante en esquina superior derecha** o ambos (sin forzar cambio a `sidebarTab = 'chat'` ni abrir `sidebarCollapsed` cuando se usa el modo flotante).
  - Ventana flotante con tamaños **compacto** y **ampliado**, botones de **minimizar/expandir** e **historial de tiradas** en tiempo real de la sesión.
  - Preferencias individuales de **animaciones configurables** y **sonidos configurables** (reparando de paso `playSfx('spell')` -> `'thunder'` en `lightning_triggered`).
  - Diseño responsive validado en `1728×864`, `1280×800`, `1024×768`, `850×700` y temas claro/oscuro.
- **Rama pequeña sugerida:** `feat/floating-dice-tray-and-preferences`.
- **Dependencias:** Etapa 0 aprobada. *(No depende de nuevas garantías de autorización en servidor.)*

#### Subetapa 2B — Tiradas secretas al DM autenticado y migración del RNG al servidor *(BLOQUEADA por Hito S1 — Pendiente)*
- **Alcance técnico:**
  - Enrutar tiradas secretas (`/gmroll`, `/gr` y `secret: true`) al emisor **y** a los DMs autenticados de la sala, sin filtrar nunca a otros jugadores ni reproducir pistas públicas.
  - Derivar `sender` desde la sesión autenticada del socket (eliminando suplantación en `RollDice`).
  - Migrar iniciativa (`rollTokenInitiative`, `handleRollSheetInitiative`) y recargas (`rollActionQuick`) desde `Math.random()` en cliente al motor del servidor (`server/src/dice.rs`).
- **Rama pequeña sugerida:** `fix/secret-rolls-dm-routing-and-server-rng`.
- **Dependencias:** **Subetapa 2A** + **Hito S1 (Pendiente)** (`ADM-001`, `ADM-002`, `SEG-003` y `SEG-004` alcance S1: tiradas secretas al emisor y DM autenticado).
- **Riesgos:** Solapamiento de la ventana flotante con la barra superior o el zoom HUD en `850×700`, o fuga de tiradas secretas antes de autenticar el rol DM; mitigar validando las 4 resoluciones en ambos temas y bloqueando 2B detrás de S1.
- **Criterios de aceptación (Etapa 2 completa):** En modo flotante ninguna tirada cambia `sidebarTab` ni abre `sidebarCollapsed`; las preferencias persisten por usuario; todas las tiradas de juego usan `dice.rs` y las secretas solo las ven el autor y el DM autenticado.

---

### Etapa 3 — Resolución Automática de Combate
- **Objetivo:** Permitir seleccionar un ataque, habilidad o conjuro, designar uno o varios objetivos o un área AoE, y resolver automáticamente tiradas, salvaciones, daño, resistencias y estados con autoridad del servidor.
- **IDs del catálogo cubiertos:** `ATA-001`, `ATA-002`, `CON-001` a `CON-003`, `TAT-001`, `TAT-002`, `TSA-001`, `COM-001` a `COM-003`, `EFE-001` a `EFE-003`, `INI-001`, `INI-002`.
- **Alcance técnico:**
  - Normalizar modelo de datos en `protocol.ts` / `protocol.rs` / `dnd5e.ts` / `fiveEToolsImport.ts`:
    - Unificar claves de atributo (`STR`..`CHA`) eliminando `'DES'`/`'SAB'`/`'ATAQUE'` en `STARTER_SPELLS_5E`.
    - Añadir `resolution_type: 'attack' | 'save' | 'auto'`, `damage_type`, `half_on_save`, `is_healing`, `range_ft`, `aoe_shape`, `aoe_size_ft`, `upcast_formula`, `applied_condition` y `rounds`.
    - Añadir defensas a `Token`/`CharacterSheet`/`MonsterTemplate`: `damage_resistances`, `damage_vulnerabilities`, `damage_immunities`, `condition_immunities`.
  - Selector de objetivos individuales y modo de colocación de AoE (círculo, cono, cubo, línea) conectado a `MED-004`.
  - Validación estricta para **no resolver como salvación un ataque con tirada de ataque ni viceversa**.
  - Motor de resolución en servidor (`server/src/combat.rs` apoyado en `dice.rs`): ataque vs CA (ventaja/desventaja/bonificadores/críticos), salvación vs CD por objetivo, daño completo/mitad/nulo, aplicación de resistencias/vulnerabilidades/inmunidades y estados con duración.
  - Flujo de **confirmación manual del DM** en casos ambiguos (borde de AoE, cobertura dudosa, objetivos ocultos) y **reversión/corrección** mediante snapshot previo de la operación.
  - Tarjeta resumen detallada en chat (y visor flotante si aplica).
- **Ramas pequeñas sugeridas:**
  1. `feat/combat-schema-normalization-and-defenses`
  2. `feat/board-targeting-and-aoe-capture`
  3. `feat/server-combat-resolution-and-revert`
- **Dependencias:** **Subetapa 1B** (`MOV-003` + `MED-004`), **Subetapa 2B** (resultados/RNG servidor) y **Hito S1 (Pendiente)** (autorización WS, identidad del remitente y aislamiento de sala). No puede iniciarse sin S1 cerrado.
- **Riesgos:** Complejidad de reglas D&D 5e con efectos especiales o conjuros sin daño; mitigar soportando confirmación DM y edición/reversión directa de cada objetivo.
- **Criterios de aceptación:** Ningún ataque se resuelve como salvación ni viceversa; todas las tiradas y deducciones de PG ocurren en servidor; el DM puede revertir un lote completo restaurando PV y condiciones previas; pruebas unitarias en Rust y TypeScript cubren críticos, mitad por salvación, resistencias e inmunidades.

---

### Etapa 4 — Editor de Mapas 2D *(Módulo Central Separado)*
- **Objetivo:** Construir el módulo de autoría de mapas inspirado funcionalmente en Dungeondraft, Crosshead Studios y Nimblehold, separado del tablero de juego en vivo y conectado al modelo de escenas del VTT.
- **IDs del catálogo cubiertos:** `MAP-001` a `MAP-008`, `TER-001` a `TER-004`, `EDI-001` a `EDI-003`, `PAR-004`, `OBJ-001`, `OBJ-002`, `GAL-003`, `DIB-002`.
- **Alcance técnico:**
  - Nueva vista/workspace `MapEditor.svelte` desacoplada de `VttBoard.svelte`.
  - Herramientas de **terrenos** (pinceles, mezcla de texturas, montañas/laderas/elevaciones 2D, ríos/lagos/cascadas/costas, caminos/senderos).
  - Herramientas de **habitaciones y edificios** (generación de suelos + paredes automáticas, paredes con estilo y pilares, puertas/ventanas, escaleras, techos/plantas).
  - Herramientas de **objetos y decoración** (catálogo de recursos original, agrupación/prefabs, copiar/pegar/duplicar/rotar, recoloreado/variantes).
  - **Capas**, **pila Deshacer/Rehacer** (`history.ts`), **guardado automático**, **plantillas** y **exportación/importación** (PNG, JSON nativo, `.dd2vtt`).
  - Publicación directa como escena reutilizable consumible por el tablero 2D y preparada con metadatos de altura para 3D.
- **Ramas pequeñas sugeridas:**
  1. `feat/map-editor-shell-history-and-layers`
  2. `feat/map-editor-terrain-water-and-paths`
  3. `feat/map-editor-rooms-walls-and-portals`
  4. `feat/map-editor-objects-prefabs-and-export`
- **Dependencias:** **Subetapa 1A** (`PAR-*`, `B2D-*`) para prototipado de lienzo/herramientas locales del editor; **Hito S1 (Pendiente)** es obligatorio antes de habilitar guardado/publicación autorizada de escenas en servidor y **Hito S3 (Pendiente)** antes de subir/almacenar recursos externos o archivos binarios (`GAL-001`, `GAL-003`).
- **Riesgos:** Peso de proyectos grandes en JSON/SQLite o texturas en WebGL; mitigar usando capas serializables compactas, compresión de texturas y guardado incremental.
- **Criterios de aceptación:** Crear un mapa desde cero con terreno, agua, camino, habitación, puertas y muebles; deshacer/rehacer pasos; exportar `.dd2vtt`/JSON y cargarlo en el tablero 2D sin pérdida de paredes ni rejilla.

---

### Etapa 5 — Escenarios Avanzados
- **Objetivo:** Elevar la inmersión táctica y visual con iluminación diferenciada, visibilidad autoritativa en servidor, niebla persistente y efectos ambientales unificados.
- **IDs del catálogo cubiertos:** `ILU-001` a `ILU-003`, `VIS-001` a `VIS-003`, `FOG-001`, `FOG-002`, `AMB-001` a `AMB-003`, `CAP-001` a `CAP-003`.
- **Alcance técnico:**
  - Diferenciar luz brillante/tenue y visión en oscuridad (`darkvision_ft`) en 2D/3D, más parpadeo opcional de fuentes.
  - Añadir barreras unidireccionales y cerraduras en puertas (`PAR-002`, `PAR-003`).
  - Sincronizar/filtrar niebla de guerra y visibilidad de tokens desde servidor (`FOG-002`) para que jugadores no reciban coordenadas de enemigos tras paredes o niebla no explorada.
  - Consolidar `AmbientSettings` eliminando los campos legados `weather` y `ambient_light`, y añadir soporte opcional para mapas animados (`AMB-003`).
  - Ocultación automática de capa `roofs` cuando un token entra en un edificio.
- **Ramas pequeñas sugeridas:**
  1. `feat/bright-dim-light-and-darkvision`
  2. `feat/server-fog-and-token-visibility-filtering`
  3. `feat/ambience-consolidation-and-animated-maps`
- **Dependencias:** Etapa 4 (mapas con edificios/puertas/alturas) y **Hito S2 (Pendiente)** (filtrado autoritativo por jugador y protección de secretos DM, heredando **Hito S1**). No puede cerrarse sin S2.
- **Riesgos:** Coste de CPU al recalcular visibilidad por jugador en servidor; mitigar calculando por escena solo al mover tokens/abrir puertas y cacheando polígonos.
- **Criterios de aceptación:** Un jugador no recibe en red tokens ocultos tras muros cerrados; Darkvision permite ver en escala de grises sin luz; puertas cerradas con llave solo las abre el DM.

---

### Etapa 6 — Construcción y Experiencia 3D
- **Objetivo:** Llevar el tablero 3D de estado experimental/parcial a paridad funcional real con el 2D, aprovechando alturas de terreno y edificios del editor.
- **IDs del catálogo cubiertos:** `B3D-001` a `B3D-006`, `OBJ-001`, `TOK-003`, `GAL-002`.
- **Alcance técnico:**
  - Corregir redimensionado dinámico de `groundGeo` cuando cambia `grid.size` o dimensiones del mapa (`B3D-002`).
  - Paridad de herramientas en 3D: regla, plantillas AoE, selector de objetivos, pines, dibujos, multiselección, arrastre de props y cancelación con `Escape` (`B3D-003`).
  - Niebla de guerra real y recorte de visibilidad por paredes en 3D (`B3D-004`).
  - Integrar `MonsterTemplate.model_id` con `miniaturesCatalog.ts` y unificar `AssetsPropsModal` + `SceneryGalleryModal`.
  - Renderizar elevaciones/laderas y edificios multinivel provenientes del editor de mapas (`TER-002`, `EDI-002`) y añadir cargador validado de modelos `.glb`/`.gltf` (`B3D-005`).
- **Ramas pequeñas sugeridas:**
  1. `fix/3d-grid-resize-and-tools-parity`
  2. `feat/3d-fog-walls-and-props-editing`
  3. `feat/3d-terrain-elevation-buildings-and-gltf`
- **Dependencias:** **Subetapa 1B**, Etapa 4 y Etapa 5 (hereda **Hito S1** e **Hito S2**; la importación de recursos/modelos requiere **Hito S3**).
- **Riesgos:** Fugas de memoria WebGL o caída de FPS en GPU integradas; mitigar con reutilización de geometrías/materiales, límite de luces activas y modos de calidad (`low`/`medium`/`high`).
- **Criterios de aceptación:** Cambiar de vista 2D a 3D conserva selección, herramientas, puertas, niebla y objetivos de combate sin fugas de memoria WebGL.

---

### Etapa 7 — Integración General, Rendimiento y Auditoría Final
- **Objetivo:** Consolidar arquitectura, persistencia, rendimiento, accesibilidad y cobertura integral de pruebas antes de cerrar versión estable.
- **IDs del catálogo cubiertos:** `SYN-001` a `SYN-003`, `UX-001` a `UX-003`, `CMP-001`, `CMP-002`, `PER-004`, `PER-005`, `BES-001`.
- **Alcance técnico:**
  - Modularizar `server/src/ws.rs` (2.451 líneas) por dominios (`rest_api.rs`, `ws_combat.rs`, `ws_scene.rs`, `ws_campaign.rs`) y `client/src/App.svelte`.
  - Robustecer `server/src/db.rs`: ejecución no bloqueante (`spawn_blocking`/worker), transacciones explícitas en borrados e importaciones, tabla de migraciones versionada, índices y manejo real de errores SQLite.
  - Evitar pérdidas por `RecvError::Lagged` en WebSocket con resincronización automática y desalojo de salas inactivas en `AppState.rooms`.
  - Completar categorías `class`/`race` en `compendium.rs`, corregir los IDs duplicados `"srd-wolf"`/`"srd-bugbear"` en `bestiary.rs` y añadir script `test` en `client/package.json`.
  - Auditoría final de accesibilidad (teclado/ARIA/contraste en ambos temas) y pruebas de regresión 2D + 3D en las 4 resoluciones objetivo.
- **Ramas pequeñas sugeridas:**
  1. `refactor/server-modules-and-async-sqlite`
  2. `feat/ws-resync-and-room-eviction`
  3. `test/e2e-accessibility-and-performance-audit`
- **Dependencias:** Etapas 3 y 6, y cierre completo de **Hito S1**, **Hito S2** e **Hito S3 (Pendiente)**.
- **Criterios de aceptación:** `npm run check`, `npm run build`, pruebas de cliente y `cargo test` ampliados pasan al 100%; auditoría de seguridad y rendimiento sin hallazgos críticos abiertos.

---

## 3. Línea de Trabajo Independiente: Seguridad Paralela *(Estado actual: Hitos S1, S2 y S3 Pendientes)*

Esta línea corre **en paralelo** a las etapas funcionales y sus tres hitos (`S1`, `S2`, `S3`) —todos actualmente **pendientes**— actúan como **bloqueos reales** sobre cualquier implementación que requiera identidad autenticada, permisos DM/jugador, filtrado de secretos o mutaciones seguras en servidor:

| Hito (Estado) | Qué desbloquea al cerrarse | Qué queda bloqueado mientras siga pendiente |
|---|---|---|
| **Hito S1 — Pendiente** | Autorización REST/WS (`ADM-001`, `ADM-002`, `SEG-001`, `SEG-002`), aislamiento de salas (`SEG-003`), anti-suplantación de `sender`, fix `Option<Option<T>>`, validación numérica/económica (`BuyShopItem`, `GrantLoot`), RNG servidor y **`SEG-004` alcance S1** (`private_notes` en REST/WS y enrutamiento secreto de `/gmroll` solo a emisor y DM autenticado). | **Subetapa 1B** (movimiento autoritativo), **Subetapa 2B** (tiradas secretas al DM y RNG servidor), **Etapa 3** (combate automático), y guardado/publicación autorizada de escenas en **Etapa 4**. |
| **Hito S2 — Pendiente** | **`SEG-004` alcance S2**: filtrado autoritativo de escena y visibilidad del DM en servidor (tokens en capa `gm`, enmascaramiento de `hide_name` y ficha privada, pines ocultos, broadcast filtrado de handouts y tokens fuera de línea de visión / tras muros `FOG-002`). | **Etapa 5** (escenarios avanzados, niebla y visibilidad autoritativa) y cierre de paridad de niebla en **Etapa 6**. |
| **Hito S3 — Pendiente** | Validación de URLs/MIME en servidor, almacenamiento seguro de recursos subidos y saneamiento completo de `AssetsPropsModal` / `localStorage`. | Carga segura de assets/modelos externos en **Etapas 4 y 6** y cierre de **Etapa 7**. |

| Área de seguridad | Brecha actual detectada en auditoría | Acción requerida | Hito límite |
|---|---|---|---|
| **Autenticación y sesiones** | `gm_secret` en texto plano solo al enviar `Join`; si está vacío cualquiera entra como DM; sin tokens para REST. | Emitir token/sesión firmada por conexión y sala; exigir política segura cuando no hay PIN; verificación en tiempo constante / hash. | **Hito S1 (Pendiente)** |
| **Autorización REST y WS** | Ningún endpoint `/api/*` exige auth; `allowed_gm` nunca se comprueba tras `Join`; `POST /api/campaigns` usa `INSERT OR REPLACE`. | Middleware/guardas de rol DM o propietario en cada mutación WS y REST; prohibir sobrescritura de campañas/manuales builtin. | **Hito S1 (Pendiente)** |
| **Aislamiento de salas** | `SwitchScene` (`ws.rs:1645`) carga cualquier `scene_id` de la DB sin comprobar `room_id`. | Validar `scene.room_id == current_room.id` en cada operación de escena, handout o token. | **Hito S1 (Pendiente)** |
| **Anti-suplantación de remitentes** | `Chat`, `RollDice` y `PingMap` aceptan `sender` arbitrario enviado por el cliente. | Ignorar `sender` entrante para identidad y derivarlo siempre del `RoomUser` autenticado en servidor. | **Hito S1 (Pendiente)** |
| **Protección de info privada (alcance S1: sesión, campaña y tiradas)** | `CampaignInfo.private_notes` expuesto en `GET /api/campaigns`, `Welcome` y `CampaignUpdated`; `/gmroll` y `secret: true` no se enrutan al DM autenticado. | Omitir `private_notes` para no-DM en REST/WS y enrutar tiradas secretas únicamente al emisor y DMs autenticados (`SEG-004` alcance S1). | **Hito S1 (Pendiente)** |
| **Filtrado de escena DM y visibilidad (alcance S2)** | Tokens en capa `gm`, nombre/ficha real de `hide_name`, pines ocultos, broadcasts sin filtrar en `UpsertHandout`/`DeleteHandout`/`ShowHandoutToPlayers` y enemigos tras muros/niebla se envían íntegros a jugadores. | Proyectar payloads de escena por rol en servidor (`filter_for_player`) antes de serializar REST/WS (`SEG-004` alcance S2 y `FOG-002`). | **Hito S2 (Pendiente)** |
| **Validación de acciones en servidor** | `BuyShopItem` acepta `price_gp < 0`; `GrantLoot` solo da ítems a `token_ids[0]` y acepta monedas negativas; `UpdateToken` tiene bug `Option<Option<T>>`; `NaN`/`Infinity` sin validar. | Deserializador `double_option`, validación de rangos/finitud y enums tipados, RNG en servidor para iniciativa/combate/recargas. | **Hito S1 (Pendiente)** |
| **Seguridad de recursos y archivos** | Sin endpoint seguro de subida binaria; URLs en `POST /api/assets` sin validación servidor; `AssetsPropsModal` pasa URL sin `sanitizeMediaUrl` en un flujo. | Validar esquemas/tamaño/MIME en servidor y cliente; sanitizar `localStorage` macros y URLs antes de persistir o renderizar. | **Hito S3 (Pendiente)** |

---

## 4. Decisiones que Requieren Confirmación (Usuario + ChatGPT)

*(Ninguna de estas 7 decisiones está aprobada ni implementada. Las alternativas técnicas se incluyen únicamente como referencia para facilitar la revisión.)*

1. **Política de autenticación sin PIN de DM:** Cuando una campaña se crea sin `gm_secret`, ¿cualquiera puede reclamar rol DM al conectarse (solo recomendado para mesas locales confiables) o debe generarse automáticamente un código de anfitrión/DM obligatorio?
   - *Alternativa técnica sugerida (pendiente de aprobación):* Generar automáticamente un código DM aleatorio al crear la campaña cuando el campo quede vacío y permitir desactivar el requisito solo con una bandera explícita de "mesa local abierta".
2. **Autoridad del movimiento frente a paredes:** Si un jugador intenta mover su token a través de una pared cerrada, ¿el servidor debe **bloquear y revertir** el movimiento por defecto con un botón de "DM permite atravesar / modo fantasma", o solo bloquear en cliente cuando esté activado en la escena?
   - *Alternativa técnica sugerida (pendiente de aprobación):* Validar la colisión en servidor por defecto cuando `walls` estén presentes y ofrecer al DM un interruptor temporal por token o escena para ignorar obstáculos.
3. **Resolución automática de combate — umbral de confirmación:** En conjuros AoE o ataques automáticos, ¿aplicar daño inmediatamente tras confirmar el lanzador (con botón de "Deshacer/Revertir" para el DM) o abrir una pausa previa de aprobación del DM por defecto?
   - *Alternativa técnica sugerida (pendiente de aprobación):* Ejecución directa para ataques simples confirmados por el lanzador con snapshot reversible por el DM, reservando pausa previa opcional cuando haya objetivos ocultos o casos ambiguos.
4. **Criterio de intersección en AoE:** Para conos, círculos y líneas sobre cuadrícula 5e, ¿usar criterio "toca la casilla/centro del token" (estilo D&D 5e en cuadrícula) o intersección geométrica exacta configurable por escena?
   - *Alternativa técnica sugerida (pendiente de aprobación):* Soportar intersección geométrica de la huella del token (`size × grid.size`) con parámetro configurable por escena (`grid_cell` vs `exact_geometry`).
5. **Almacenamiento de recursos e imágenes del Editor de Mapas:** ¿El editor guardará los assets subidos por el usuario como archivos en disco gestionados por el servidor (nuevo endpoint autenticado `/api/uploads`) o manteniendo URLs/WebP optimizados en SQLite?
   - *Alternativa técnica sugerida (pendiente de aprobación):* Guardar archivos binarios en un directorio gestionado por el servidor con hash/MIME validado tras Hito S3 y almacenar solo metadatos y rutas relativas en SQLite.
6. **Alcance del soporte 3D:** ¿Priorizar modelos procedurales ligeros + importación `.glb`/`.gltf` opcional en Etapa 6, o mantener exclusivamente el catálogo procedural propio ampliado?
   - *Alternativa técnica sugerida (pendiente de aprobación):* Mantener el catálogo procedural como base ligera y añadir cargador `.glb`/`.gltf` optativo con límite de triángulos/tamaño en Etapa 6.
7. **Persistencia de historial de chat y macros:** ¿Guardar historial de chat y macros en SQLite por campaña/usuario en lugar de memoria volátil y `localStorage`?
   - *Alternativa técnica sugerida (pendiente de aprobación):* Persistir últimos mensajes de chat por campaña en SQLite (filtrando susurros/secretos) y sincronizar macros por perfil sin perder caché local de respaldo.

---

## 5. Reglas de Organización del Trabajo (Obligatorias para Todas las Etapas)

1. **No desarrollar varias funcionalidades grandes en una misma rama.**
2. **Usar ramas pequeñas** por tarea o grupo estrechamente relacionado (`feat/...`, `fix/...`, `docs/...`).
3. **Nunca trabajar directamente sobre `main`.**
4. **No fusionar PR sin autorización explícita del usuario.**
5. **Mantener compatibilidad** con las funciones ya existentes.
6. **No reemplazar módulos funcionales** sin justificarlo previamente.
7. **Agregar pruebas unitarias y funcionales** por cada cambio de lógica o protocolo.
8. **Ejecutar `npm run check`** en `client/` antes de cada commit/PR.
9. **Ejecutar `npm run build`** en `client/` para verificar empaquetado de producción.
10. **Ejecutar las pruebas pertinentes del cliente y servidor** (`node --test ...` y `cargo test`).
11. **Validar en navegador** las resoluciones habituales: `1728×864`, `1280×800`, `1024×768` y `850×700`.
12. **Verificar temas claro y oscuro** en cada cambio de interfaz.
13. **Probar regresiones 2D y 3D** antes de dar por cerrada una etapa.
14. **Actualizar esta hoja de ruta** (y el catálogo maestro si cambia un estado) después de cada PR fusionado.
15. **Registrar explícitamente** qué pruebas fueron realmente ejecutadas y cuáles fueron solamente propuestas.

---

## 6. Registro de Verificación de la Etapa 0

### Pruebas realmente ejecutadas en esta auditoría
- `client/`: `npm run check` (`svelte-check --tsconfig ./tsconfig.app.json && tsc -p tsconfig.node.json`) — **Pasó** (0 errores, 0 advertencias).
- `client/`: `node --test tests/board2d.test.ts tests/security.test.ts` — **16/16 pruebas pasaron**.
- `server/`: `cargo test` — **1/1 prueba pasó** (`dice::tests::parses_standard_and_advantage_rolls`).

### Pruebas propuestas (no ejecutadas en esta tarea documental)
- `npm run build` (no requerido al no modificar código fuente en esta rama documental; obligatorio en toda rama de código).
- Pruebas visuales en navegador en `1728×864`, `1280×800`, `1024×768`, `850×700` y temas claro/oscuro.
- Pruebas multicliente WebSocket de autorización, aislamiento de salas y regresión 2D/3D.
