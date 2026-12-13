# Especificación Maestra de Referencia — Fase 1

> Fecha: 2026-12-13. Base: `origin/main` @ `4f2c1d1`. Documentos fuente: [Nivel20](./REVERSE_ENGINEERING_NIVEL20.md) · [Roll20](./REVERSE_ENGINEERING_ROLL20.md) · [QuarkMat](./REVERSE_ENGINEERING_QUARKMAT.md) · [Crosshead/Nimblehold](./REVERSE_ENGINEERING_CROSSHEAD.md) · [Dungeondraft](./REVERSE_ENGINEERING_DUNGEONDRAFT.md) · [Índice de evidencias](./EVIDENCE_INDEX.md).

## 0. Alcance real de evidencia y líneas base separadas

### 0.1 Techo de evidencia en plataformas de referencia

| Plataforma | Acceso logrado | Techo de evidencia |
|---|---|---|
| **Nivel20** | Sitio, compendio, ficha propia, campañas, `tracking_log` y **Tablero Virtual en vivo (`/tabletop/<id-sala>`)** con sesión propia | **Directa en UI web y en VTT 3D/2D en vivo** (galerías 3D tras Oro; vista jugador/iniciativa en campaña VTT = `NO_VERIFICADA`) |
| **QuarkMat** | Landing, entrada por nick sin cuenta, **sala 3D propia en vivo (`?room=<id-sala>`)**, 2.ª pestaña como Jugador y YouTube `@QuarkMat` | **Directa en tablero 3D en vivo y comparativa GM vs Jugador** (`Generar con IA`, esculpido, importación de archivos, música/voz y reglas de mesa = solo interfaz observada) |
| **Roll20** | Sitio público, `dice-roller`, `token-maker` y `help.roll20.net`; **VTT bloqueado por Cloudflare (403)** | Directa en herramientas públicas; **documental** en VTT (`INACCESIBLE` en vivo) |
| **Crosshead / Nimblehold** | Sitio público, packs Dungeondraft y devlogs; software Nimblehold tras Patreon ($20/mes) | Directa en web; **documental/anunciada** en Nimblehold (`INACCESIBLE` en vivo) |
| **Dungeondraft** | Sitio público, Modding API, Wiki y esquema `.dd2vtt` | **Documentación oficial** (editor de escritorio no instalado) |

### 0.2 Distinción obligatoria respecto a Tablero D&D

Este documento distingue explícitamente tres planos distintos (sin modificar `docs/MASTER_FEATURE_CATALOG.md` ni `docs/PHASE_ROADMAP.md` en este PR):

1. **Estado observado en plataformas de referencia:** verificado en navegador o documentación oficial según la tabla §0.1.
2. **Estado funcional de Tablero D&D según `docs/MASTER_FEATURE_CATALOG.md`:** corresponde a la línea base documental de Etapa 0 (`ac683ce`), **no se re-auditó el código fuente en esta fase**.
3. **Estado real de los hitos de seguridad en `main` (2026-12-13):**
   - **S1-A** (Identidad y sesiones autenticadas): **completado y fusionado**.
   - **S1-B** (Autorización REST y WS): **completado y fusionado**.
   - **S1-C** (Aislamiento de datos por campaña/sala): **completado y fusionado**.
   - **S1-D** (Enrutamiento de tiradas secretas `/gmroll` al emisor y al DM autenticado): **completado y fusionado** (`4f2c1d1`).
   - **S1-E** (Validación de entradas/acciones en servidor): **pendiente**.
   - **S1-F** (RNG autoritativo del servidor para iniciativa, combate y recargas): **pendiente**.
   - **Hito S1 (global):** **todavía incompleto** (no puede declararse cerrado hasta completar `S1-E` y `S1-F`).
   - **Hito S2** (Filtrado autoritativo de escena DM: capa `gm`, `hide_name`, pines/handouts ocultos y niebla/visibilidad `FOG-002`): **pendiente**.
   - **Hito S3** (Seguridad de recursos y archivos subidos): **pendiente**.

## 1. Comparativa funcional

Leyenda: **D** = `CONFIRMADA_DIRECTAMENTE` (probada/ejecutada en vivo), **Doc** = `CONFIRMADA_DOCUMENTACIÓN`, **P** = `OBSERVADA_PARCIALMENTE` (solo interfaz o parcial sin ejecución), **An** = `ANUNCIADA`, **—** = sin evidencia, ausente o `NO_VERIFICADA`.

| Capacidad | Nivel20 | Roll20 | QuarkMat | Nimblehold | Dungeondraft | Tablero D&D (catálogo Etapa 0 / estado seguridad en `main`) |
|---|---|---|---|---|---|---|
| Tablero 2D | D (vista cenital 2D) | Doc | D (tapete combate) | — | — | Implementado (B2D) |
| Tablero 3D | D (WebGL + calidades) | — | D (WebGL + terreno 3D) | — | — | Experimental (B3D) |
| Cuadrícula cuadrada / hex | Cuadrada D | Doc (Square + Hex) | **D (Square + Hex + seguir relieve)** | — | — | Cuadrada impl.; **Hex pendiente** |
| Reglas diagonales | — | Doc | — | — | — | Implementado (MED-002) |
| Capas | D (7: `Tejados..Oculta`) | Doc (5 capas) | — (por terreno/objetos) | — | Doc (niveles/capas) | Parcial (7 capas, CAP-001; filtrado servidor pendiente en **S2**) |
| Niebla de guerra | D (UI DM; efecto jugador —) | Doc (Hide/Reveal gratis) | D (pincel 1/3/5 + ver como jugador) | — | — | Parcial (FOG-001; filtrado autoritativo pendiente en **S2**) |
| Iluminación dinámica | D (emisión en token + sombras) | Doc (Plus/Pro: bright/dim) | D (presets luz) | An (interior + sombras) | Doc (`Light2D` + LOS) | Parcial (ILU-001; bright/dim pendiente) |
| Paredes / barreras / cerraduras | D (`Editar muros`) | Doc (One-Way, Secret, Locked) | P (biblioteca kits muros UI) | An | Doc (`Wall`, `Portal`) | Parcial (sin one-way ni lock; validación autoritativa de colisión/movimiento depende de **S1-E**) |
| Medición / plantillas AoE | D (Medir, AoE círculo, Señalar) | Doc (medición) | **D (Línea/Círculo/Cono/Cuadrado con pin y ft/m/cas)** | — | Doc (medición) | Parcial en 2D; **no en 3D** |
| Tokens (PG, estados, tamaño, ocultar) | D (tamaño, capa, ocultar, peana, orientación 2D) | Doc (3–4 barras, 40+ markers, auras) | D (PG, condiciones, tamaño/escala, rotar Q/E, oculto invisible al jugador) | — | — | Parcial (TOK-001..004; filtrado `hide_name` en **S2**; validación de payload y fix `Option<Option<T>>` en **S1-E**) |
| Multiselección de tokens | — | Doc | D (no soportada con Shift+Click) | — | Doc (`SelectTool`) | Parcial en 2D (MOV-002) |
| Fichas y creación de PJ | D (ficha) / P (setup) | Doc | — (solo PG/condiciones/tiradas) | — | — | Implementado (PER-001/002) |
| Compendio / bestiario | D | Doc | — | — | — | Parcial (CMP-001, BES-001) |
| Iniciativa / turnos | D (`tracking_log` + timer) | Doc (Turn Tracker) | D (lista `Iniciativa`) / P (`Pedir tirada` UI) | — | — | Parcial (INI-001/002) |
| Daño/curación desde tarjeta de chat | D (`tracking_log`) | — | — | — | — | Parcial (EFE-003 manual; validación de daño en servidor (**S1-E**) y RNG autoritativo en combate (**S1-F**)) |
| Chat: susurros y tiradas secretas | D (visibilidad 4 modos) | Doc (`/w`, `/gmroll`, `/sr`, `/ssr`) | P (`Secreta` en dados/rápidas UI) | — | — | **`/gmroll` implementado en `main` (S1-D)**; `/w`, `/sr` y `/ssr` **pendientes** |
| Macros / tiradas rápidas | D (`Acciones` en ficha) | Doc (`%{}`/`@{}`, barra) | D (`Tiradas rápidas` 1-clic por ficha) | — | — | Parcial (DAD-002) |
| Dibujo libre en mapa | D (ausente en VTT) | Doc (Freehand, formas, texto) | D (`Lápiz` + formas 3D + limpiar) | — | — | Parcial (DIB-001; DIB-002 pend.) |
| Biblioteca de recursos / galerías 3D | P (48+78 tras **Oro**) | Doc (Art Library) | D (minis) / P (17 kits objetos UI) | An (1350 modulares) | Doc (`.dungeondraft_pack`) | **Implementado gratis** (48+78) |
| Editor de mapas / terreno | — | (vía Dungeon Scrawl) | D (presets) / P (esculpir, IA UI) | An (laderas, ríos, edificios) | Doc (tiling, cuevas, dispersión) | Pendiente (Etapa 4; herramientas locales en Etapa 4; guardado validado en servidor (**S1-E**) y subida segura de archivos (**S3**)) |
| Audio / voz integrados | D (sonido chat/dados) | Doc (Jukebox) | P (música 18 pistas, voz UI) | — | — | Jukebox/SFX parcial (SYN-003); sin voz |
| Exportar / importar | D (PDF ficha, escenas) | Doc (importa UVTT) | D (exporta `.qmtable.json`) / P (importar UI) | An (mapas animados) | Doc (PNG/`.dd2vtt`) | Importa `.dd2vtt`; no exporta |

## 2. Comparativa visual (tableros reales observados en vivo)

| Aspecto | Nivel20 VTT | QuarkMat | Roll20 (documental/gráfico) |
|---|---|---|---|
| Estructura | Barra superior densa (9 bloques + submenús) + barra ayuda contextual + panel lateral derecho colapsable (`Chat y dados` / `Ajustes`) + panel selección arriba izq. | Canvas 3D limpio a pantalla completa: barra superior compacta + 2 docks inferiores (izq. 4 botones, centro 4 botones) + dial de cámara abajo der. + drawers derechos al abrir editor/fichas | Barra izq. de herramientas/capas + panel derecho fijo (Chat/Library/Journal) |
| Responsive ≤1024 / 850 px | A 1024/850 colapsa menú en `... Más`; con chat abierto (~570 px en 850×700) deja lienzo estrecho | A 850×700 colapsa barra superior a **solo-icono** (36 px) y repliega el dial de cámara a botón 40×40 | Web pública colapsa a hamburguesa ≤1024; VTT `INACCESIBLE` |
| Tema y fricción | Claro/Oscuro; galerías 3D bajo muro `Oro`; publicidad en web/lobby | Oscuro; sin cuenta ni anuncios ni paywall en flujo base; failover automático si cae el GM | Oscuro; iluminación dinámica y foreground tras suscripción |

## 3. Inventario de herramientas (consolidado)
Cámara/zoom (dial táctil + WASD/QE + `Restablecer vista` + `Vista 3D`), cuadrícula (cuadrada/hex + `Seguir terreno`), capas (`Tejados..Oculta`), tokens (PG, condiciones, tamaño/escala, rotación, orientación 2D, ocultar, duplicar, bloquear), medición multi-unidad (`ft/m/cas`), AoE fijables, dibujo 3D (`Lápiz`), pings (`Alt+Click`, `Señalar`), niebla (`Ver como jugador`, pinceles 1/3/5, zonas exploradas, muros), iluminación/ambiente (presets, lluvia/nieve/viento/relámpagos, calidad FPS), chat/dados 3D/secretos/iniciativa, multiescena (`Traer jugadores aquí`, `Zona de reaparición`) y editor de terreno/objetos/edificios/exportación.

## 4. Diferencias DM vs Jugador (observadas en vivo en QuarkMat y documentadas en Roll20/Nivel20)

| Función | DM / GM | Jugador | Evidencia |
|---|---|---|---|
| Editor de mapas, grilla, niebla de guerra, multiescena (`Traer jugadores aquí`), reglas de mesa y exportar mesa | Sí | **Oculto en UI** | QuarkMat `D` |
| Tokens marcados `Oculta a los jugadores` / capa GM | Semitransparente / visible | **Invisible en escena y DOM** | QuarkMat `D` + Roll20 `Doc` |
| Bloqueo de cámara y límite de tokens por jugador | Configura | Sujeto a límite | Nivel20 `D` + QuarkMat `D` |
| Party Toolbox / Failover de GM | Mueve/divide grupo | Asume GM si el GM se desconecta (QuarkMat) | Roll20 `Doc` + QuarkMat `D` |
| Tiradas secretas y visibilidad en chat | Recibe secretos | Emite `/gmroll` | Nivel20 `D` + Roll20 `Doc` + `S1-D` en `main` |

## 5. Flujos de interacción y funciones diferenciales

1. **Entrada sin fricción (QuarkMat):** landing → nick → sala efímera por enlace → el jugador entra con un clic como `Jugador` sin registro.
2. **Tirada → aplicar daño/curación (Nivel20 `tracking_log`):** botón directo en tarjeta de tirada del chat.
3. **Medición / AoE en 3D con pin y multi-unidad (QuarkMat):** muestra `ft / m / casillas` a la vez y permite fijar/desfijar por autor.
4. **Iniciativa con `Tiradas rápidas` 1-clic (QuarkMat):** cada ficha tiene botón rápido configurable que alimenta y ordena la lista `Iniciativa`.
5. **Colapsado inteligente de UI en 850×700 (QuarkMat vs Nivel20):** QuarkMat colapsa la barra superior a iconos y oculta el dial de cámara al abrir drawers, evitando comprimir el lienzo bajo un chat ancho.
6. **Diferenciales adicionales:** `Opciones avanzadas` de FPS/calidad (Nivel20), macro-lenguaje `%{}`/`@{}` y barreras one-way (Roll20), suelo→muros→luz + `.dd2vtt` (Dungeondraft).

## 6. Ventajas y desventajas observadas

- **Nivel20:** + VTT gratuito muy completo (capas, niebla, zonas de reaparición, presets de calidad/FPS, ficha 5e profunda y `tracking_log`); − galerías 3D bloqueadas en Oro, sin dibujo libre en VTT, sin botón de borrar sala, anuncios intrusivos, chat ancho en 850 px.
- **QuarkMat:** + experiencia 3D inmediata sin cuenta ni paywall, dial de cámara, AoE 3D con multi-unidad, `Ver como jugador`, exportación `.qmtable.json` y failover de GM; − sin hojas completas 5e, sin multiselección `Shift+Click` de tokens, niebla requiere cargar mapa antes.
- **Roll20:** + madurez de macros, iluminación bright/dim, barreras one-way y Party Toolbox; − VTT bloqueado tras login/Cloudflare y capacidades clave de pago.
- **Nimblehold / Dungeondraft:** + flujo rápido suelo→muros→luz, tiling inteligente, dispersión, `.dd2vtt`; − escritorio/pago/beta privada sin demo web.

## 7. Oportunidades priorizadas para Tablero D&D

Veredictos: **Ya existe / Existe parcialmente / No existe / Existe pero necesita mejoras / No conviene implementarla / Requiere decisión de diseño**.

| # | Oportunidad | Estado actual (catálogo / `main`) | Veredicto | Complejidad | Dependencias reales de seguridad/etapa | Prioridad |
|---|---|---|---|---|---|---|
| 1 | Aplicar daño/curación desde tarjeta de tirada | Parcial (EFE-003) | Existe pero necesita mejoras | M | Etapa 2A/3 + **S1-E** (validación de daño) y **S1-F** (RNG autoritativo de combate) (`S1-A..D` ya en `main`) | **Alta** |
| 2 | Barreras unidireccionales y puertas bloqueadas/secretas | Parcial (PAR-002/003) | No existe (one-way, lock, secret) | M | **S1-E** (validación de colisión/puertas) + **Hito S2** (visibilidad) | **Alta** |
| 3 | Luz brillante/tenue + visión nocturna | Pendiente (ILU-002, VIS-002) | No existe | M-A | PAR-001 + **Hito S2** | **Alta** |
| 4 | Paridad 3D de regla multi-unidad, AoE fijables, dibujo y pings (`Alt+Click`) | Pendiente en 3D (B3D-003) | No existe en 3D | M-A | B3D-001, MED-001..003 (tarea de cliente/paridad 3D; independiente de S1) | **Alta** |
| 5 | Solicitud grupal `Pedir tirada` / iniciativa y failover/control de sesión | Parcial (INI-002) | Existe parcialmente | B-M | INI-001 + **S1-F** (RNG autoritativo de iniciativa en servidor) | **Alta** |
| 6 | Susurros `/w` y modalidades `/sr` `/ssr` (complementando `/gmroll` ya cubierto por `S1-D`) | `/gmroll` **implementado en `main` (`S1-D`)**; `/w`, `/sr`, `/ssr` **no existen** | Existe parcialmente / necesita ampliación | B | Protocolo de chat sobre `S1-D` (completado); validación de entrada en **S1-E** | **Alta** |
| 7 | Ocultación autoritativa en servidor + previsualización `Ver como jugador` | Parcial (`ADM-001`, `FOG-002`) | Existe pero necesita mejoras | M | **Hito S2** (pendiente) | **Alta** |
| 8 | Exportar `.dd2vtt` y exportar/importar mesa completa (`.json`) | Parcial (MAP-003) | No existe (export) | B-M | PAR-001, ILU-001 (exportación independiente en cliente; importación/subida segura requiere **Hito S3**) | Media |
| 9 | Controles de rendimiento/FPS (30/60/100/MAX, calidad 2D/3D) + colapso solo-icono en ≤850 px | Parcial (UX-001) | Existe pero necesita mejoras | B | B3D-001, UX-001 (independiente, sin bloqueo de seguridad) | Media |
| 10 | Cuadrícula hex (incl. 3D) | Pendiente (B2D-004) | **Requiere decisión de diseño** | A | `geometry.ts` (Etapa 1A; independiente) | Media |
| 11 | Macros sincronizados (`%{}`/`@{}`) / Tiradas rápidas 1-clic | Parcial (DAD-002) | **Requiere decisión de diseño** | A | CHT-001, DAD-002 (diseño de sintaxis y persistencia; independiente de S1) | Media |
| 12 | Party Toolbox (mover/dividir grupo entre escenas) | No existe | No existe | M | CAP-002 (sobre `S1-B`/`S1-C` ya en `main`; diseño de vista multi-escena por jugador) | Media |
| 13 | Editor de mapas: suelo+muros+luz, tiling, dispersión, prefabs, undo/redo | Pendiente (Etapa 4) | No existe | A | Etapa 4 (herramientas locales independientes; guardado validado depende de **S1-E** y subida de assets de **Hito S3**) | Media |
| 14 | Terreno/agua/caminos con elevación (Nimblehold/QuarkMat) | Pendiente (Etapa 6) | No existe | MA | Etapas 4 y 6 (escena/3D; visibilidad/medios en S2/S3) | Baja |
| 15 | Mapas animados | Pendiente (AMB-003) | **Requiere decisión de diseño** | M | **Hito S3** (validación de medios) | Baja |
| 16 | Terreno 3D generado por IA (QuarkMat) | No existe | **No conviene implementarla** ahora (coste, privacidad, dependencia externa) | MA | — | Descartada |
| 17 | Galerías 3D gratis (48+78 modelos propios) y dibujo 2D | Implementado (GAL-002, DIB-001) | **Ya existe en Tablero D&D** (ventaja competitiva vs Nivel20 Oro) | — | — | Mantener |

Complejidad: B baja, M media, A alta, MA muy alta (estimaciones preliminares, sin spike).

## 8. Requisitos técnicos sugeridos y criterios de aceptación

- **Daño desde chat:** `dice_rolled` con `intent` estructurado + WS `apply_damage {roll_id, target_ids[], mode}` en servidor con snapshot reversible y autorización DM/propietario. *Aceptación:* deduce temp HP + resistencias en servidor; el DM revierte el lote; 0 RNG en cliente.
- **Paridad 3D (regla, AoE, ping, niebla):** raycast plano/relieve en `VttBoard3D.svelte` usando las mismas fórmulas que 2D (`geometry.ts` / `aoe.ts`), con pines individuales y desbloqueo/aviso claro cuando no hay mapa. *Aceptación:* medir y dibujar AoE en 3D devuelve exactos `ft/m/cas` y captura los mismos tokens que 2D.
- **Calidad/FPS y responsive ≤850 px:** selector de calidad/FPS en Three.js + barra colapsable a solo-icono en `850×700` sin comprimir el lienzo bajo un chat ancho. *Aceptación:* verificación visual en `1728×864`, `1280×800`, `1024×768` y `850×700` en temas claro y oscuro.
- **Barreras, luz, hex y `.dd2vtt`:** `Wall.kind` con `one_way{side}`, puertas `locked`/`secret`, `bright_ft`/`dim_ft`/`darkvision_ft`, coordenadas axiales hex y serializador `.dd2vtt` con test de ida y vuelta frente al importador existente, completando antes los hitos de seguridad que correspondan a cada flujo (**S1-E** para validaciones en servidor, **S1-F** para RNG autoritativo, **S2** para visibilidad/filtrado y **S3** para medios/archivos).

## 9. Tareas restantes para una Segunda Fase

1. **Roll20 VTT en vivo:** solo si el usuario provee una cuenta gratuita para pasar la puerta de login/Cloudflare.
2. **Nivel20 VTT en campaña vinculada + vista jugador:** probar tracker de iniciativa dentro del VTT y validar qué ve un segundo participante en una sala de prueba.
3. **QuarkMat funciones de solo-UI:** probar manualmente esculpido de terreno/agua, colocación de kits de construcción, importación `.glb`/`.qmtable.json`, `Pedir tirada` con jugador respondiendo, audio y voz.
4. **Nimblehold y Dungeondraft en vivo:** revisar videos de YouTube de Nimblehold o probar ejecutable si hay acceso Patreon; grabar flujos en Dungeondraft si el usuario posee licencia.
5. **Grabación de videos:** capturar recorridos en video real si el entorno de pruebas habilita grabador (en Fase 1 solo hubo secuencias de capturas).
