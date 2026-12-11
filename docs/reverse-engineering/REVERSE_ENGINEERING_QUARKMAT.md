# Ingeniería inversa — QuarkMat

> Fecha: 2026-12-11. Directorio de evidencia: `evidence/quarkmat/` (**vacío por diseño**, ver §0).

## 0. Estado: acceso directo NO REALIZADO

**La exploración directa del navegador en QuarkMat no se llevó a cabo.** El subagente de navegador asignado terminó con `RESOURCE_EXHAUSTED (429): Individual quota reached` (reinicio estimado ~27 h) antes de producir ninguna observación. No se cambió de modelo ni se reintentó sin autorización.

Consecuencias:
- No existe ninguna captura, video, prueba de nick, sala, cámara, miniaturas, medición, AoE, dados ni chat realizada por nosotros.
- **Ninguna función de QuarkMat figura como CONFIRMADA_DIRECTAMENTE.**
- Las únicas fuentes disponibles son resúmenes de búsqueda web (secundarios, no verificados en las URL originales) y el catálogo del repositorio (`docs/MASTER_FEATURE_CATALOG.md`, verificación previa 2026-12-10 de `quarkmat.com` y `@QuarkMat`).
- **La Fase 2 debe repetir esta auditoría de forma directa** (ver tareas pendientes).

## 1. Información de fuentes públicas (no verificada directamente)

| Función | Clasificación | Fuente / explicación | Estado en Tablero D&D |
|---|---|---|---|
| VTT 3D en navegador, sin instalación | ANUNCIADA | Sitio oficial según búsqueda web + catálogo | Existe parcialmente (B3D-001 implementado, experimental en paridad) |
| Jugadores entran por enlace, sin cuenta | ANUNCIADA | Búsqueda web ("no accounts for players") | Parcial (`?room=`, invitado — CAM-001) |
| GM abre sala con un clic y elige/crea campo de batalla | ANUNCIADA | Búsqueda web | Parcial (CampaignHub) |
| Terreno 3D generado por IA a partir de texto (opcional) | ANUNCIADA | Búsqueda web; **requiere decisión de diseño** (coste, dependencia externa) | No existe |
| Subir mapa 2D y alinear a la cuadrícula | ANUNCIADA | Búsqueda web | Existe (B2D-006) pero sin 3D alineado (B3D-002 parcial) |
| Biblioteca de miniaturas/monstruos + importar propios | ANUNCIADA | Búsqueda web | Existe (48 miniaturas procedurales); importación GLB: no existe (B3D-005) |
| Niebla de guerra dinámica que talla el terreno 3D | ANUNCIADA | Búsqueda web | Experimental (B3D-004) |
| Regla 3D, plantillas de área, cuadrícula cuadrada/hex | ANUNCIADA | Búsqueda web | Regla/AoE: 2D parcial, 3D no existe (B3D-003); hex no existe |
| Dados compartidos, iniciativa, marcas, luces | ANUNCIADA | Búsqueda web | Parcial |
| "Bring players here", "Call for initiative", pings | ANUNCIADA | Catálogo previo (video del canal) | Cámara enfocada: parcial (B2D-007); iniciativa grupal: parcial (INI-002) |
| Formato interno de modelos 3D importables | NO_VERIFICADA | Sin documentación | — |
| Sincronización en tiempo real, rol DM vs jugador, cámara, tokens | INACCESIBLE (para nosotros) | No se probó | — |

## 2. Responsive
No evaluado (INACCESIBLE para esta fase).

## 3. Hipótesis a validar en Fase 2 (no son hechos)
1. ¿El nick es una pantalla previa a la sala o se pide dentro de ella?
2. Controles de cámara 3D (órbita/pan/zoom) y atajos.
3. Cómo se visualiza la medición y plantillas en 3D y si se comparten.
4. Qué ve un jugador respecto al DM (niebla, miniaturas ocultas).
5. Rendimiento en equipos modestos.
