<script lang="ts">
  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <div
    class="help-modal"
    role="dialog"
    aria-label="Guía de funciones del Tablero VTT"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="help-header">
      <div>
        <h2>Guía de Funciones y Controles</h2>
        <span class="subtitle">Referencia completa actualizada del Tablero VTT</span>
      </div>
      <button class="close-btn" onclick={onClose} title="Cerrar">✕</button>
    </header>

    <div class="help-body">
      <section class="help-section">
        <h3>1. Navegación y Cámara</h3>
        <ul>
          <li><strong>Mover cámara (Paneo):</strong> Mantén <strong>Clic derecho</strong> (o botón central) y arrastra en cualquier parte del mapa, incluso cuando uses reglas.</li>
          <li><strong>Zoom:</strong> Usa la <strong>rueda del ratón</strong> (hace zoom hacia la posición del puntero).</li>
          <li><strong>Ping en el mapa:</strong> Usa <strong>Alt + Clic izquierdo</strong> o elige la herramienta <strong>Ping</strong> para enviar una onda visual sincronizada a toda la sala.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>2. Creador de Personajes (Reglas 5e), Importador PDF y Hoja 5e</h3>
        <ul>
          <li><strong>Creador Reglamentario en 6 pasos (<code>✨ Crear PJ</code>):</strong> Incluye más de <strong>20 Razas/Subrazas</strong> (con regla opcional Tasha <code>+2/+1</code>), <strong>14 Trasfondos</strong>, <strong>13 Clases</strong> (hasta Artífice y Multiclase opcional), <strong>28 Armas</strong>, <strong>15 Armaduras</strong> y <strong>6 Paquetes de Equipo</strong>.</li>
          <li><strong>Validación estricta de Atributos y Habilidades:</strong> La <em>Matriz Estándar</em> (<code>15,14,13,12,10,8</code>) y las tiradas <code>4d6kh3</code> intercambian valores sin duplicarlos, la <em>Compra de Puntos</em> respeta el límite de <strong>27 puntos</strong> (<code>8–15</code>), y las habilidades respetan las elecciones permitidas por <em>Clase, Raza y Trasfondo</em> (con opción <em>🔓 Modo Libre</em> para homebrew).</li>
          <li><strong>Importador de Fichas PDF (<code>📄 Importar Ficha PDF</code>):</strong> Permite subir fichas PDF exportadas de <strong>Nivel20</strong> o D&amp;D 5e (o pegar su texto), detectando nombre, clases/multiclase, atributos, ataques, salvaciones, monedas y notas (incluye carga rápida de ejemplo <em>Fus'roh'dha</em>).</li>
          <li><strong>Hoja D&amp;D 5e y Barra Táctica:</strong> Incluye tiradas en 1 clic de las 18 habilidades, salvaciones, recursos de clase, grimorio, inventario con peso/sintonización, descansos corto/largo, salvaciones de muerte y botón <strong>📣 Enviar al Chat</strong> en el Compendio.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>3. Bestiario, Creador de Bestias y Gestor de Encuentros</h3>
        <ul>
          <li><strong>Catálogo SRD y Personalizado:</strong> Abre <strong>Bestiario</strong> en la barra superior para buscar criaturas por nombre o tipo, desplegar <code>1x Mapa</code> al instante, <strong>Clonar</strong> variantes o pulsar <strong>+ Crear Bestia / PNJ</strong> con imagen, VD/PX, visión en la oscuridad y fórmula de dados de HP.</li>
          <li><strong>Gestor de Encuentros y Dificultad 5e:</strong> Añade varias criaturas con <strong>+ Encuentro</strong>, indica cuántos PJs y de qué nivel son, y verás en vivo si el encuentro es <em>Fácil, Medio, Difícil o Mortal</em>.</li>
          <li><strong>Despliegue Múltiple y Patrullas:</strong> Al desplegar un encuentro puedes activar <strong>Tirar HP aleatorio</strong> (usa la fórmula de cada monstruo) e <strong>Iniciativa por Patrulla</strong> (agrupa y comparte iniciativa por tipo de enemigo), además de elegir si aparecen visibles o emboscados en la <strong>Capa DM</strong>.</li>
          <li><strong>Multiataque y Recarga Automática:</strong> Los monstruos con multiataque muestran el botón naranja <code>⚡ Multiataque</code> en la barra inferior para lanzar toda su secuencia en 1 clic. Las habilidades con recarga (ej. <code>Recarga 5-6</code>) se marcan agotadas al usarse y tiran <code>1d6</code> automáticamente al inicio del turno de esa criatura.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>4. Reglas, Plantillas Fijables (AoE) y Dibujo en Mapa</h3>
        <ul>
          <li><strong>Reglas y Formas 5e:</strong> En el menú de herramientas tienes <strong>Regla lineal</strong> (o <code>Shift + Arrastrar</code>), <strong>Área circular</strong>, <strong>Cono (5e)</strong>, <strong>Cubo (5e)</strong> y <strong>Línea / Rayo (5 ft)</strong>.</li>
          <li><strong>Fijar Plantillas en el Mapa (<code>📌</code>):</strong> Activa <em>Fijar plantilla al soltar</em> para dejar áreas de conjuro persistentes sobre el escenario (ej. <em>Telaraña, Nube de Oscuridad</em>) hasta que las limpies.</li>
          <li><strong>Pincel Libre y Texto en Mapa:</strong> Dibuja trazos tácticos o haz clic con <strong>Texto en el mapa</strong> para rotular salas/notas en tu color elegido (públicas o secretas como <em>Nota DM</em>).</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>5. Mapa, Ajuste de Rejilla y Escenas</h3>
        <ul>
          <li><strong>Cargar Mapa:</strong> En <strong>🗺️ Mapa ▾</strong> puedes subir una imagen desde tu carpeta (se optimiza automáticamente a WebP) o pegar una URL, e indicar cuántas casillas de ancho y alto ocupa el mapa para alinearlo automáticamente.</li>
          <li><strong>Ajustar casillas del mapa:</strong> Usa <strong>📐 Ajustar casillas del mapa…</strong> en <strong>🗺️ Mapa ▾</strong> en cualquier momento para reescalar la imagen a una cantidad exacta de casillas.</li>
          <li><strong>Ajuste de Rejilla:</strong> En <strong>🗺️ Mapa ▾</strong> ajusta el <strong>Tamaño de casilla (px)</strong>, <strong>Desplazamiento X/Y</strong> y <strong>Opacidad</strong> para alinear la cuadrícula con cualquier mapa.</li>
          <li><strong>Múltiples Escenas:</strong> En <strong>🎬 Escenas ▾</strong> crea nuevas escenas y cambia entre ellas en vivo para toda la sala.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>6. Modo DM, Visión, Niebla, Luz y Clima</h3>
        <ul>
          <li><strong>Modo DM:</strong> Actívalo en <strong>⚙️ Ajustes ▾ → Conexión</strong> para ver la <strong>Capa DM</strong>, ver las barreras trazadas, atravesar muros libremente y ver la niebla semitransparente.</li>
          <li><strong>Niebla con Memoria de Exploración:</strong> Las zonas que tus tokens ya visitaron quedan en penumbra tenue para recordar el mapa explorado, mientras la visión actual se ve nítida.</li>
          <li><strong>Muros, Puertas Interactivas (<code>🚪</code>) y Ventanas (<code>🪟</code>):</strong> En <strong>👁️ Visión ▾</strong> dibuja muros sólidos (bloquean luz y paso), <strong>Puertas</strong> (con botón clicable sobre el mapa para abrir/cerrar en vivo) y <strong>Ventanas</strong> (dejan pasar la visión pero bloquean el movimiento de jugadores).</li>
          <li><strong>Iluminación y Clima:</strong> También en <strong>👁️ Visión ▾</strong> cambia luz ambiental, clima VFX o abre el <em>Panel de ambientación avanzado</em>.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>7. Chat, Dados y Combate</h3>
        <ul>
          <li><strong>Comandos de dados:</strong> Escribe <code>/r 1d20+5</code>, <code>/r 2d20kh1</code> (ventaja), <code>/r 2d20kl1</code> (desventaja), <code>/r 4dF</code> (Fate) o <code>/gmroll 1d20</code> para tiradas secretas.</li>
          <li><strong>Combate e Iniciativa:</strong> En la pestaña <strong>Combate</strong> de la barra derecha ordena iniciativas, tira <code>1d20</code> rápido y avanza turnos con <strong>Siguiente turno ▶</strong>.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>8. Campañas, Permisos y Diario / Handouts (Módulo D)</h3>
        <ul>
          <li><strong>Gestor de Campañas (🏰 Campañas):</strong> Creá múltiples campañas aisladas con su propio código de sala, descripción, escenas y <strong>PIN secreto de DM</strong> opcional.</li>
          <li><strong>Permisos y Visión por Jugador:</strong> Como DM podés asignar un <strong>Propietario</strong> a cada token desde <em>Tokens ▾</em> (Todos, Solo DM o un jugador específico). Los jugadores solo pueden mover sus propios tokens o los libres, y su Niebla de Guerra calcula la visión únicamente desde sus fichas asignadas.</li>
          <li><strong>Diario y Handouts (📜 Diario):</strong> Creá notas, cartas, lore e ilustraciones organizadas por carpetas. Podés marcarlas como visibles para jugadores o usar <strong>👁️ Mostrar a todos</strong> para proyectar el handout en la pantalla de toda la mesa al instante.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>9. Manuales, Compendio SRD 5.1 e Importador 5e.tools (Módulo 0)</h3>
        <ul>
          <li><strong>Catálogo SRD 5.1 ampliado (📚 Manuales):</strong> Incluye el <em>Manual Base SRD 5.1 (Español)</em> precargado con más de 40 conjuros (Trucos a Nv 9), objetos mágicos, las 15 condiciones oficiales, reglas y acciones de combate, subclases, dotes, trasfondos y un Bestiario ampliado de más de 30 criaturas (de CR 1/8 a Lich CR 21).</li>
          <li><strong>Importador JSON nativo y formato <code>5e.tools</code>:</strong> En <em>Manuales → Importar</em> podés pegar o subir archivos <code>.json</code> tanto en formato del VTT como en formato directo de <strong>5e.tools</strong> (<code>spell</code>, <code>monster</code>, <code>item</code>, <code>feat</code>, <code>race</code>, <code>background</code>, <code>condition</code>, <code>action</code>); el sistema limpia las etiquetas <code>&#123;@damage&#125;</code>/<code>&#123;@hit&#125;</code> y los importa automáticamente.</li>
          <li><strong>Dotes y Mecánicas Automáticas:</strong> Las razas, subclases, dotes y conjuros de los manuales activos alimentan el asistente <strong>✨ Crear PJ</strong>. Al elegir dotes (ej. <em>Duro</em>, <em>Móvil</em>, <em>Afortunado</em>, <em>Conjurador de Guerra</em>) o subclases, se aplican automáticamente bonos de HP, velocidad, recursos y multiataque por nivel.</li>
          <li><strong>Puntos de Conjuro (DMG):</strong> Tanto en el Creador de Personajes como en la pestaña <em>Conjuros</em> de la Hoja 5e podés activar <strong>Puntos de Conjuro</strong> en lugar de espacios tradicionales; al lanzar un conjuro descuenta su costo y se restauran en Descanso Largo.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>10. Iluminación Ambiental, Selección Múltiple, XP y PDF (Mejoras Roll20/Nivel20)</h3>
        <ul>
          <li><strong>Vista como Jugador y Cámara Grupal:</strong> Como DM podés activar <strong>👁️ Vista Jugador</strong> en la barra superior para simular la niebla y ocultamiento real, o usar <strong>📍 Centrar cámara de todos</strong> en <em>⚙️ Ajustes ▾</em> para enfocar a toda la mesa en tu vista.</li>
          <li><strong>Selección Múltiple y Duplicado Rápido:</strong> Usá <code>Shift + Clic</code> en varios tokens o <code>Shift + Arrastrar</code> en el fondo para mover grupos enteros juntos (y <code>Ctrl + Arrastrar</code> para regla rápida). El botón <strong>📋 Duplicar</strong> clona el token numerándolo automáticamente.</li>
          <li><strong>Rotación, Cono de Visión y PG Temporales:</strong> Rotá tokens con <code>↺ / ↻</code> (o teclas <code>Q</code> / <code>E</code>) y elegí un cono de visión (<code>60°–360°</code>). Los <strong>PG Temporales</strong> muestran barra cyan y absorben daño antes de restar PG normales.</li>
          <li><strong>Luz Ambiental, Climas y UVTT:</strong> En <em>👁️ Visión ▾</em> alterná <em>Día / Atardecer / Noche / Oscuridad</em> y climas <em>Tormenta (relámpagos)</em> o <em>Viento</em>, y en <em>🗺️ Mapa ▾</em> importá mapas <code>.dd2vtt / .uvtt</code> con cuadrícula, muros y puertas automáticas.</li>
          <li><strong>Efectos con Duración, PX y PDF:</strong> Añadí efectos temporales por rondas en la barra del token (se descuentan al avanzar turnos), repartí <strong>⭐ PX</strong> en la pestaña <em>Combate</em>, subí de nivel desde la hoja y exportala con <strong>🖨️ PDF</strong> o alterná tema <strong>☀️ / 🌙</strong>.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>11. Escenografía, Galería de Arte, Map Pins y Botín / Tienda (Bloque 2)</h3>
        <ul>
          <li><strong>Escenografía y Luces (🌲 Escena):</strong> Colocá objetos en el mapa (hogueras y antorchas con iluminación dinámica real, cofres, árboles, columnas, mesas y trampas secretas DM), bloquealos para evitar movimientos accidentales o arrastralos libremente si sos DM.</li>
          <li><strong>Galería de Arte:</strong> Guardá tus propios mapas, avatares y objetos en la pestaña <em>Galería</em> para reutilizarlos con 1 clic en cualquier escena.</li>
          <li><strong>Map Pins (📍):</strong> Elegí <em>Colocar Pin en mapa</em> en el menú de herramientas, poné título/notas o vinculalo a un <strong>Handout del Diario</strong>; al hacer clic en el pin se abre la nota o el handout al instante.</li>
          <li><strong>Botín y Tienda (💰 Botín):</strong> El DM puede repartir oro (dividido o completo) y objetos a las fichas seleccionadas; los jugadores pueden comprar equipamiento en la <em>Tienda de Aventurero</em> descontando su oro automáticamente.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>12. Vista 3D / 2.5D Opcional, Miniaturas Verticales y Calidad Gráfica (Bloque 3)</h3>
        <ul>
          <li><strong>Modo 3D (🧊 3D):</strong> Alterná entre vista cenital 2D y perspectiva 3D inclinable con rotación libre de mesa (<code>↺ -45° / 0° / ↻ +45°</code>) y control de inclinación (<code>20°–62°</code>).</li>
          <li><strong>Miniaturas Verticales (Standees):</strong> En modo 3D las fichas se levantan sobre peanas con sombra proyectada, orden de profundidad y orientación automática hacia la cámara. Al seleccionar un token podés usar <strong>📷 Vista desde ficha</strong> para acercar la perspectiva.</li>
          <li><strong>Calidad Gráfica:</strong> En <em>⚙️ Ajustes ▾</em> elegí entre <em>Alta</em>, <em>Media</em> o <em>Baja (Ahorro GPU)</em> para ajustar resolución, antialias y densidad de clima según el equipo.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>13. Jukebox (Música y SFX), Macros Rápidas y Modo Móvil (Bloque 4)</h3>
        <ul>
          <li><strong>Jukebox sincronizado:</strong> Abre <em>🎵 Audio</em> en la barra superior para reproducir 5 pistas ambientales procedurales sin conexión (Taberna, Mazmorra, Bosque nocturno, Batalla épica, Lluvia y truenos) o una URL externa MP3/OGG sincronizada para toda la sala.</li>
          <li><strong>Efectos de sonido (SFX) y volumen local:</strong> El DM (o la mesa) puede disparar efectos en vivo (Dados, Espada, Crítico, Hechizo, Puerta, Monedas, Pifia); las tiradas de dados reproducen sonido automáticamente. Cada jugador ajusta su propio volumen o silencia el audio localmente.</li>
          <li><strong>Tirada rápida y Macros rápidas:</strong> En el menú <strong>🎲 Dados ▾</strong> de la barra superior puedes tirar dados al instante (con opción <em>Secreta</em>), lanzar accesos rápidos (Iniciativa, Percepción, Ventaja, Curación) o pulsar <em>+ Macro</em> para guardar fórmulas o mensajes personalizados en tu navegador.</li>
          <li><strong>Modo móvil y panel colapsable:</strong> Usa el botón <code>◨ / ◧</code> en la barra superior para ocultar o mostrar la barra lateral y aprovechar toda la pantalla, con diseño adaptable en pantallas de menos de 900 px.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>14. Centro de Campaña Pre-Tablero y Barra Táctica de Token</h3>
        <ul>
          <li><strong>Centro de Campaña (Hub):</strong> Al abrir la aplicación accedes primero a la pantalla de campaña (estilo Nivel20) para elegir o crear campaña, configurar tu nombre/rol DM, revisar personajes y fichas, preparar escenas, abrir el Bestiario, Diario, Manuales o Botín, y luego pulsar <strong>🎲 Entrar al Tablero Virtual</strong>. Dentro del tablero puedes volver en cualquier momento con <strong>← Campaña</strong>.</li>
          <li><strong>Barra superior ordenada:</strong> Los módulos de partida están agrupados de forma limpia en <em>Herramientas</em>, <em>Capas</em>, <em>Mapa</em>, <em>Visión</em>, <em>Escenas</em>, <em>Fichas</em>, <em>Sesión</em>, <em>Dados</em> y <em>Campaña</em>.</li>
          <li><strong>Barra Táctica de Token:</strong> Al seleccionar cualquier personaje o criatura en el mapa aparece su barra inferior con barra de PG e Iniciativa rápida (<em>🎲 Init</em>), además de 5 pestañas desplegables:
            <ul>
              <li><em>⚔️ Ataques:</em> Multiataque, ataques y recargas con tirada completa o de ataque/daño por separado.</li>
              <li><em>✨ Conjuros:</em> CD de salvación y bono de ataque mágicos, control rápido de espacios de conjuro (<code>− / +</code>) y lanzamiento directo.</li>
              <li><em>🛡️ Salvaciones:</em> Las 6 características (FUE–CAR) con botones para tirada de característica y tirada de salvación (con estrella ★ en las competentes).</li>
              <li><em>🎯 Habilidades:</em> Buscador instantáneo y las 18 habilidades D&amp;D 5e con modificador calculado (competencia ● y pericia ◆) listas para tirar en 1 clic.</li>
              <li><em>⚙️ Token:</em> Rotación, cono de visión, aura, duplicado, avatar, condiciones y efectos temporales.</li>
            </ul>
          </li>
        </ul>
      </section>

      <section class="help-section">
        <h3>15. Sistema de 7 Capas, Visión por Equipos y Luz/Visualización de Token (Bloque 5)</h3>
        <ul>
          <li><strong>Menú Capas (7 capas):</strong> Desde <em>Capas</em> en la barra superior puedes elegir la capa activa (<code>Suelo</code>, <code>Mobiliario</code>, <code>Rivales</code>, <code>Tokens</code>, <code>Entorno</code>, <code>Techos</code> y <code>Capa DM</code>) y, como DM, ocultar (<code>👁️/🚫</code>) o bloquear (<code>🔒/🔓</code>) cada capa en tiempo real para todos.</li>
          <li><strong>Visión compartida por equipos:</strong> Asigna el equipo de cada ficha (<code>Jugadores</code>, <code>Aliados</code>, <code>Rivales</code> o <code>Neutral</code>) para que los jugadores compartan automáticamente la niebla de guerra con sus aliados.</li>
          <li><strong>Luz propia y propiedades visuales del token:</strong> En la pestaña <em>⚙️ Token</em> de la barra inferior puedes ajustar radio y color de luz propia, ocultar el nombre a los jugadores, cambiar el token de capa o alternar su visualización en modo 3D entre peón vertical y ficha plana sobre el suelo.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>16. Controles de Ajustes, Sesión y Escenas (Bloque 6)</h3>
        <ul>
          <li><strong>Menú Ajustes (⚙️ Ajustes ▾):</strong> Copia un enlace directo de invitación (<code>?room=...</code>), gestiona la conexión a la sala, muestra la <em>estela de movimiento</em>, ajusta la calidad gráfica, modo oscuro/claro, pantalla completa, abre la Guía o vuelve al Centro de Campaña; como DM también puedes bloquear o centrar la cámara de todos los jugadores.</li>
          <li><strong>Menú Sesión (DM):</strong> Aplica daño o curación grupal, ejecuta descansos cortos o largos automáticos (PG, dados de golpe, espacios de conjuro, Pacto y recursos), accede a Encuentro/Iniciativa y reparte PX.</li>
          <li><strong>Menú Escenas:</strong> Clona la escena actual completa con <em>Guardar como nueva</em> y marca una <em>Zona de reaparición</em> donde aparecerán los nuevos personajes.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>17. Biblioteca con Carpetas y Editor Avanzado de Token (Bloque 7)</h3>
        <ul>
          <li><strong>Biblioteca organizada:</strong> En <em>Escenografía y Biblioteca</em> organiza mapas, tokens y objetos en carpetas privadas (<code>🔒</code>) o públicas (<code>🌐</code>), busca por texto y filtra por etiquetas (<code>#etiquetas</code>).</li>
          <li><strong>Editor avanzado de Token:</strong> Pulsa <em>✏️ Editar</em> en la barra inferior del token para configurar sus 6 secciones: Lo esencial, Aspecto 2D/3D, Visión, Iluminación/Aura, Capa/Permisos y Guardado en Biblioteca.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>18. Galerías 3D de Miniaturas (48) y Escenografía (78) (Bloques 8–9)</h3>
        <ul>
          <li><strong>Galería de Miniaturas 3D:</strong> Desde <em>Mesa → Galería de Miniaturas 3D</em> (o desde el Editor de Token) elige entre 48 modelos 3D listos para usar (14 Personajes, 18 Criaturas y 16 Rivales) con buscador y filtros.</li>
          <li><strong>Galería de Escenografía y Construcciones:</strong> Explora 78 piezas modulares 3D (31 de Entorno, 25 Objetos —muchos con luz cálida— y 22 Construcciones/Tejados) con rotación, escala y asignación de capa antes de colocarlas.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>19. Motor 3D Real (Three.js) y Panel de Ambientación (Bloque 10)</h3>
        <ul>
          <li><strong>Vista 3D Real:</strong> Al activar <em>🧊 3D</em>, el tablero pasa a una escena tridimensional con suelo iluminado, luces puntuales dinámicas de antorchas/hogueras/tokens, miniaturas y standees sobre peana circular de equipo, muros y puertas 3D clicables, estelas y partículas climáticas.</li>
          <li><strong>Panel de Ambientación:</strong> Abre <em>☀️ Ambientación</em> para usar la brújula solar (<code>0°–360°</code>), 9 presets de iluminación, 10 presets climáticos sin alterar la luz, controles individuales de lluvia, nieve, viento, niebla atmosférica, selector de cielo y botón <em>⚡ Lanzar relámpago</em> sincronizado.</li>
        </ul>
      </section>

      <section class="help-section">
        <h3>20. Persistencia y Modo Ejecutable Único</h3>
        <ul>
          <li><strong>Guardado automático:</strong> Todas las campañas, escenas, mapas, muros, escenografía, pines, galería, handouts, manuales, tokens y turnos se guardan automáticamente en SQLite (<code>vtt.db</code>).</li>
          <li><strong>Un solo ejecutable:</strong> Al compilar el cliente (<code>npm run build</code>) y el servidor (<code>cargo build --release</code>), el binario de Rust sirve tanto la web como los WebSockets en el puerto <code>3000</code>.</li>
        </ul>
      </section>
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.75);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 120;
    padding: 1rem;
  }

  .help-modal {
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 12px;
    width: 100%;
    max-width: 720px;
    max-height: 88vh;
    display: flex;
    flex-direction: column;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.75);
    overflow: hidden;
  }

  .help-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.9rem 1.15rem;
    background: #0b1120;
    border-bottom: 1px solid #1e293b;
  }

  .help-header h2 {
    margin: 0;
    font-size: 1.05rem;
    color: #f8fafc;
  }

  .subtitle {
    font-size: 0.76rem;
    color: #94a3b8;
  }

  .close-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    font-size: 1.15rem;
    cursor: pointer;
    padding: 0.25rem 0.5rem;
  }
  .close-btn:hover {
    color: white;
  }

  .help-body {
    padding: 1rem 1.25rem;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .help-section h3 {
    margin: 0 0 0.45rem 0;
    font-size: 0.88rem;
    color: #38bdf8;
    border-bottom: 1px solid #1e293b;
    padding-bottom: 0.25rem;
  }

  .help-section ul {
    margin: 0;
    padding-left: 1.2rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    font-size: 0.82rem;
    color: #cbd5e1;
    line-height: 1.4;
  }

  code {
    background: #1e293b;
    color: #fde047;
    padding: 0.1rem 0.35rem;
    border-radius: 4px;
    font-size: 0.78rem;
  }
</style>
