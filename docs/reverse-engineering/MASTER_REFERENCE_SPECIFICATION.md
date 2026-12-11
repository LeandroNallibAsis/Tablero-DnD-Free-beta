# Especificación Maestra de Referencia — Fase 1

> Fecha: 2026-12-11. Base: `origin/main` @ `4f2c1d1`. Documentos fuente: [Nivel20](./REVERSE_ENGINEERING_NIVEL20.md) · [Roll20](./REVERSE_ENGINEERING_ROLL20.md) · [QuarkMat](./REVERSE_ENGINEERING_QUARKMAT.md) · [Crosshead/Nimblehold](./REVERSE_ENGINEERING_CROSSHEAD.md) · [Dungeondraft](./REVERSE_ENGINEERING_DUNGEONDRAFT.md) · [Índice de evidencias](./EVIDENCE_INDEX.md).
> Comparado contra `docs/MASTER_FEATURE_CATALOG.md` y `docs/PHASE_ROADMAP.md` (sin modificarlos). El estado "en Tablero D&D" proviene del catálogo, **no se re-auditó el código** en esta fase; hay que validarlo antes de planificar.

## 0. Nivel real de evidencia (advertencia clave)

| Plataforma | Acceso logrado | Techo de evidencia |
|---|---|---|
| Nivel20 | Sitio/compendio/ficha/campaña/sala de registro con sesión propia del usuario | Directa para UI web; **tablero en vivo no probado** |
| Roll20 | Solo sitio público y herramientas públicas; **VTT bloqueado por Cloudflare** | Documentación oficial |
| QuarkMat | **Ninguno** (cuota del subagente agotada) | Solo fuentes secundarias → ANUNCIADA/NO_VERIFICADA |
| Nimblehold | Sitio público; software tras Patreon | Documental/anunciada |
| Dungeondraft | Sitio + docs oficiales; no se instaló | Documentación oficial |

**Ninguna función de tablero (2D/3D) fue probada en vivo en ninguna plataforma.** Esta fase no basta para fijar criterios de aceptación de interacción fina (atajos, latencia, gestos). Ver §11.

## 1. Comparativa funcional

Leyenda: D = CONFIRMADA_DIRECTAMENTE, Doc = CONFIRMADA_DOCUMENTACIÓN, An = ANUNCIADA, P = OBSERVADA_PARCIALMENTE, — = sin evidencia.

| Capacidad | Nivel20 | Roll20 | QuarkMat | Nimblehold | Dungeondraft | Tablero D&D (catálogo) |
|---|---|---|---|---|---|---|
| Tablero 2D | An | Doc | — | — | — | Implementado (B2D) |
| Tablero 3D | An (miniaturas 3D) | — | An | — | — | Experimental |
| Cuadrícula hex | — | Doc | An | — | — | Pendiente |
| Reglas diagonales | — | Doc | — | — | — | Implementado (MED-002) |
| Capas | An | Doc | — | — | Doc | Parcial |
| Niebla de guerra | An (por equipos) | Doc | An | — | — | Parcial |
| Iluminación dinámica | — | Doc (pago) | An | An | Doc | Parcial |
| Bright/dim, visión nocturna | — | Doc | — | — | — | Pendiente |
| Barreras unidireccionales/cerraduras | — | Doc | — | — | — | Pendiente |
| Medición / plantillas AoE | — | — | An | — | Doc (medición) | Parcial |
| Tokens (barras, marcadores, auras) | An | Doc | An | — | — | Parcial |
| Fichas | D (UI) | Doc | — | — | — | Implementado |
| Creación asistida de PJ | P | Doc | — | — | — | Implementado |
| Compendio / bestiario | D | Doc | — | — | — | Parcial |
| Iniciativa / turnos | D (UI) | Doc | An | — | — | Parcial |
| Daño/curación aplicado desde tarjeta de chat | D (UI) | — | — | — | — | Parcial (manual) |
| Chat: susurros y tiradas secretas | An | Doc | An | — | — | Parcial |
| Macros / token actions | An | Doc | — | — | — | Parcial |
| Dibujo | — | Doc | — | — | — | Parcial |
| Biblioteca de recursos | — | Doc | An | An | Doc | Parcial |
| Editor de mapas | — | (vía Dungeon Scrawl) | — | An | Doc | Pendiente |
| Exportar `.dd2vtt` / UVTT | — | Doc (import) | — | — | Doc | Importa; no exporta |
| Mapas animados | — | — | — | An | — | Pendiente |

## 2. Comparativa visual

| Aspecto | Nivel20 | Roll20 | QuarkMat | Crosshead |
|---|---|---|---|---|
| Layout | Web tradicional 2 columnas; sala = 2 paneles a pantalla completa (personajes | chat/dados) | VTT: barra de capas izq., Journal/Chat/Library der., toolbar (según gráfico y docs) | Sin evidencia | Sitio de marketing |
| Responsive | No colapsa hasta 850 px | Web: hamburguesa ≤1024 | Sin evidencia | Header rompe en 1280/1024 |
| Publicidad | Sí (AdSense, interstitial) | No en sitio público | Sin evidencia | No |
| Tema | Oscuro | Oscuro | Sin evidencia | Oscuro/artístico |

Comparativa visual del tablero real: **NO_VERIFICADA** (ninguno observado en vivo).

## 3. Inventario de herramientas
Ver las tablas de cada informe. Resumen de familias: navegación y cámara; cuadrícula; capas; tokens; medición/AoE; dibujo; iluminación/visión/niebla; paredes/puertas/ventanas/barreras; chat/dados/macros; fichas/combate/iniciativa; biblioteca; gestión de páginas; edición de mapas (terreno, agua, caminos, edificios, objetos, prefabs, export).

## 4. Diferencias DM vs jugador (solo documentadas; no observadas en vivo)

| Función | DM | Jugador | Fuente |
|---|---|---|---|
| Capa GM / notas | Ve y edita | No ve | Roll20 Doc |
| Turn Tracker | Abre y ordena | Lo ve | Roll20 Doc |
| Mover grupo / dividir (Party Toolbox) | Sí | No | Roll20 Doc |
| Puertas secretas/bloqueadas | Configura | Las ve cuando se descubren | Roll20 Doc |
| Tiradas secretas | Recibe | Emite `/sr`, `/gmroll` | Roll20 Doc |
| Invitar, equipos, combate | Sí | Limitado | Nivel20 (UI vista como propietario) |
| Niebla por equipos | Configura | Ve su equipo | Nivel20 An |

## 5. Flujos de interacción clave
1. **Tirada → daño** (Nivel20): tarjeta de tirada con botón "Aplicar X como daño/curación" sobre objetivo seleccionado. Hoy: manual.
2. **Ficha → acción rápida** (Nivel20/Roll20): clic en ataque en ficha/barra lanza tirada con modificadores.
3. **Party Toolbox** (Roll20): mover o dividir el grupo entre páginas.
4. **Suelo → muros → luz automáticos** (Dungeondraft): trazar forma genera suelo con tiling, muros y oclusores.
5. **Exportar `.dd2vtt`** (Dungeondraft): imagen + LOS + portales + luces en un JSON.

## 6. Funciones diferenciales
- Nivel20: combate + chat/dados en una vista; aplicar daño desde el chat; modelo gratuito.
- Roll20: ecosistema de macros/`%{}`; barreras one-way; Foreground/techos ocultables.
- QuarkMat (anunciado): sin cuenta para jugadores; terreno por IA; 3D en navegador.
- Nimblehold (anunciado): cascadas/puentes automáticos; recolor modular; sombras por altura.
- Dungeondraft: tiling inteligente, dispersión procedural, formato abierto.

## 7. Ventajas y desventajas (observadas o documentadas)
- Nivel20: + gratis, flujo combate-chat; − anuncios, 404 de rutas, parciales sin estilo, no colapsa.
- Roll20: + madurez, docs; − iluminación y foreground de pago, VTT tras Cloudflare/cuenta.
- QuarkMat: + sin instalación (anunciado); − sin evidencia propia.
- Nimblehold: + visión integrada; − beta privada, sin demo, sin multinivel/techos aún.
- Dungeondraft: + estable y abierto; − pago, escritorio, sin montañas dedicadas.

## 8. Oportunidades para Tablero D&D (priorizadas)

Decisión de estado: **Existe / Parcial / No existe / Mejorar / No conviene / Decisión de diseño**.

| # | Oportunidad | Estado actual (catálogo) | Veredicto | Complejidad | Dependencias | Prioridad |
|---|---|---|---|---|---|---|
| 1 | Aplicar daño/curación desde tarjeta de tirada (individual y lote) | Parcial (EFE-003) | Mejorar | M | S1 (autoridad), Etapa 2A | **Alta** |
| 2 | Barreras unidireccionales y puertas bloqueadas/secretas | Parcial (PAR-002/003) | No existe (one-way, lock) | M | S1/S2 | Alta |
| 3 | Luz brillante/tenue + visión nocturna | Pendiente (ILU-002, VIS-002) | No existe | M-A | PAR-001, S2 | Alta |
| 4 | Cuadrícula hex | Pendiente (B2D-004) | No existe; **decisión de diseño** (afecta medición/AoE) | A | geometry.ts | Media |
| 5 | Exportar `.dd2vtt` | Parcial (MAP-003) | No existe | B-M | PAR-001, ILU-001 | Media |
| 6 | Susurros `/w` y tiradas `/sr` `/ssr` | Parcial (CHT-002) | Mejorar | B | S1-D (hecho) | Alta |
| 7 | Macros sincronizados con `%{}`/`@{}` | Parcial (DAD-002) | **Decisión de diseño** (lenguaje propio mínimo vs. compatibilidad) | A | CHT-001 | Media |
| 8 | Party Toolbox (mover/dividir grupo) | No existe | No existe | M | CAP-002 | Media |
| 9 | Editor: suelo+muros+luz automáticos, tiling, dispersión | Pendiente (EDI-001, MAP) | No existe | A | Etapa 4 | Media |
| 10 | Prefabs, copiar/pegar, undo/redo | Pendiente (MAP-004/005/006) | No existe | M | editor | Media |
| 11 | Terreno/agua/caminos con elevación (Nimblehold) | Pendiente | No existe; Nimblehold no verificado | MA | Etapa 4/6 | Baja |
| 12 | Terreno 3D por IA (QuarkMat) | No existe | **No conviene por ahora** (coste, privacidad, dependencia externa) | MA | — | Descartada hasta decisión |
| 13 | Mapas animados | Pendiente (AMB-003) | Decisión de diseño (assets individuales vs. video) | M | S3 | Baja |
| 14 | Temporizador de turno | No existe | No existe (poco evidenciado) | B | INI-001 | Baja |
| 15 | Jugadores sin cuenta por enlace | Parcial | Ya existe parcialmente | — | CAM-001 | — |

Complejidad: B baja, M media, A alta, MA muy alta (estimaciones preliminares, sin spike).

## 9. Requisitos técnicos sugeridos (a validar)
- **Daño desde chat**: mensaje `dice_rolled` con `intent` estructurado; endpoint WS `apply_damage {roll_id, target_ids[], mode}` validado en servidor con snapshot para revertir; autorización DM/propietario.
- **Barreras**: ampliar `Wall.kind` con `one_way{side}`; puertas con `locked`/`secret`; servidor valida colisión (decisión pendiente: bloquear y revertir por defecto).
- **Luz**: `bright_ft`/`dim_ft` por fuente; `darkvision_ft` en ficha; cálculo reutilizando `computeVisibilityPolygon`.
- **Hex**: módulo puro `geometry.ts` con coordenadas axiales + tests; medición/AoE/snap parametrizados por tipo de cuadrícula.
- **Exportador `.dd2vtt`**: serializar con el esquema documentado (imagen, resolución, LOS, portales, luces); prueba de ida y vuelta con el importador existente.
- **Editor**: workspace separado, modelo JSON con capas, historial de comandos (≥50 pasos), guardado autorizado tras S1/S3.

## 10. Criterios de aceptación (propuestos)
1. Daño desde tarjeta: el servidor aplica PG con temp HP y resistencias; el DM revierte el lote; sin RNG en cliente.
2. One-way: un token no cruza de lado bloqueado; la visión pasa solo en el sentido permitido; test de integración WS.
3. Bright/dim: un jugador con darkvision 60 ve en gris a ≤60 ft sin luz.
4. Hex: regla, plantillas y snap coinciden con pruebas unitarias para ambos modos.
5. `.dd2vtt`: exportar→importar conserva dimensiones, rejilla, paredes, puertas y luces.
6. Responsive en 1728×864, 1280×800, 1024×768, 850×700, ambos temas.
Prioridades y dependencias respetan los hitos S1/S2/S3 del roadmap vigente.

## 11. Limitaciones y segunda fase
- Repetir QuarkMat con acceso directo (nick, sala propia, cámara, medición, AoE, dados, chat, DM vs jugador).
- Nivel20: probar tablero en vivo en una campaña propia (tokens, niebla, miniaturas 3D, flujo de combate) y vista de jugador.
- Roll20: si el usuario aporta cuenta gratuita, probar el VTT; de lo contrario, mantener documental.
- Nimblehold: revisar videos de YouTube enlazados (visualización, no descarga); evaluar si el usuario es mecenas.
- Dungeondraft: si el usuario lo posee, grabar flujos de edición reales.
- Video: ninguno grabado; solo capturas.
