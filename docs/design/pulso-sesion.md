# Pulso · Una sesión de principio a fin

Decisiones de producto para el prototipo. Pulso sirve para cualquier actividad, sin obligar a elegir un perfil. Este documento complementa el [plan de Booki 3](booki-3.md).

## Preferencias acordadas

- Cada sesión tiene su propia carpeta dentro de la organización elegida. Fijar el destino al empezar. Cortar genera Toma 001.mp4 y prepara Toma 002.mp4. Cerrar sesión entre tomas no crea un archivo vacío. Pausar o repetir mantiene el número de toma.
- Repetir inicia una cuenta atrás cancelable de tres segundos sin capturar imagen ni audio. Al terminar, grabar desde la marca en la línea de tiempo. Cancelar restaura el tramo anterior y deja la toma en pausa.
- Con una sola pantalla en juegos, mostrar un indicador compacto y desplegar los mandos a petición. Con dos, preferir el monitor que no muestra el juego.
- Audio predeterminado de juego con la mezcla de la salida principal del PC y micrófono apagado. Las aplicaciones dirigidas a otras salidas requieren seleccionarlas también.
- Si el perfil lo permite y hay pérdidas sostenidas, reducir primero la carga de la vista previa. Si persisten, pasar de 60 a 30 fps manteniendo resolución y audio. Si ya se graba a 30 fps, avisar. Validar marcas de tiempo variables o tramos internos compatibles para entregar un archivo por toma sin desincronización.

## Tres momentos

| Momento | A mano | Fuera del camino |
| --- | --- | --- |
| Preparar | Origen exacto, actividad de cada fuente de audio, destino, duración estimada disponible y prueba de 10 segundos | Códec, tasa de bits, contenedor, reglas de nombres y atajos se configuran una vez por perfil. |
| Grabar | Tiempo útil, estado de captura, micrófono, pausa y detener. Dos espacios configurables para acciones frecuentes. | Ocultar medidores al cerrar el mezclador. Los avisos normales esperan hasta el final. |
| Revisar | Reproducir desde la última marca, revisar cortes y elegir guardar o editar | Abrir la línea de tiempo completa y cargar efectos solo al pedirlos. |

La prueba de 10 segundos permite escuchar la mezcla y comprobar encuadre y visibilidad de Booki. Explicar dónde se guarda el temporal y ofrecer descartarlo. Nunca iniciar una prueba sin una acción explícita.

## Contrato de los mandos

- Una sola sesión gobierna widget, atajos, dock y bandeja. Cada orden lleva identificador de sesión y secuencia. El motor confirma el instante efectivo. Evitar que una respuesta tardía modifique otra toma.
- Mientras llega la confirmación, mostrar «Pausando…» o «Deteniendo…». Si el motor no responde, mostrar «Estado desconocido» y ofrecer detener el proceso con advertencia de recuperación. Nunca mostrar pausa confirmada mientras puedan seguir entrando muestras.
- Pausa de privacidad propuesta. Detener la incorporación de imagen, audio, cámara, eventos de cursor y búfer de repetición. Vaciar previsualizaciones y medidores. Exigir reanudación explícita. Un recorte posterior conserva datos en el original y no sustituye esta función.
- Pausa y reanudación continúan el mismo vídeo. El reloj útil se congela y queda una marca editable en la unión. No grabar muestras durante la pausa.
- Cortar cierra la toma y prepara la siguiente sin iniciarla. Mantener fuente, mezcla y carpeta, comprobar su disponibilidad antes de volver a grabar. Detener finaliza la sesión completa. El cierre del archivo anterior no debe bloquear la interfaz.
- Repetir vuelve a la última marca y conserva el tramo reemplazado como alternativa para deshacer. Guardar referencias a segmentos y tiempos, sin copiar el vídeo ni recodificar en directo. Excluir el tramo sustituido de la exportación predeterminada. Advertir que sigue en el proyecto. Sin marcas, ofrecer repetir desde el inicio con confirmación.
- En juegos, colocar los mandos en otro monitor disponible y conservar el foco en el juego. Si hay varios, recordar la elección por equipo. Si se desconecta, mantener el control por atajo y bandeja.
- Priorizar la fluidez del juego. Solo adaptar la grabación con autorización del perfil. Reducir primero vistas previas y animaciones. Evaluar carga sostenida para evitar cambios constantes y registrar cualquier ajuste en el resumen. No cambiar el formato de un flujo ya abierto sin validar la continuidad.
- La ventana capturada nunca cambia al abrir el mezclador ni al alternar vistas. Al desconectar un monitor, recuperar los mandos dentro del área visible y comprobar la fuente antes de continuar.

## Integración y pruebas propuestas

Aprovechar la cola de eventos de app/src/bar/screen.rs y el registro de atajos sin repetición de app/src/host/place.rs. No enviar fotogramas por la cola del dock. El motor mantiene los relojes, la codificación y la escritura. Priorizar detener y pausar sobre estadísticas y vista previa. Si se satura la cola de métricas, conservar solo el valor más reciente.

| Escenario | Criterio de aceptación propuesto |
| --- | --- |
| Pulso instalado e inactivo | Sin proceso de grabación, capturas, consultas periódicas de dispositivos ni temporizador propio. Comparar el reposo de Booki con el complemento desactivado. |
| Mandos visibles | Medir respuesta visual al pulsar, objetivo de percentil 95 inferior a 100 ms. Medir por separado el tiempo hasta que la orden se hace efectiva. |
| Mandos cerrados | Sin vista previa en vivo. Actualizar el contador visible una vez por segundo. Entregar los cambios críticos de inmediato. |
| Juego | Comparar la misma escena sin grabar, grabando y alternando el dock. Medir tiempos de fotograma, pérdidas, memoria y sincronía. |
| Edición | Probar 20 pausas y cortes cerca de un cambio de minuto. Verificar con vídeo numerado y pulsos de audio que no aparecen muestras del intervalo pausado ni se duplica audio. |
| Fallos | Simular pérdida del micrófono, falta de espacio, reinicio del dock, doble pulsación y cierre del juego. Recuperar el último tramo válido sin sobrescribir el original. |

Los objetivos son criterios para un prototipo futuro. Aún no hay mediciones del grabador.

## Segundo monitor y nombres acordados

Un panel compacto se ancla sobre el dock secundario y ajusta su posición al borde, escala y espacio útil. Muestra el encuadre, el tiempo y medidores independientes por fuente, con silencio, pico retenido y aviso de saturación. El nivel procede de las muestras que entran en la mezcla tras aplicar volumen y silencio. Distinguir una señal silenciosa de una fuente desconectada.

Probar una miniatura de 320 × 180 a 10 fps. Reutilizar la textura de captura en GPU y conservar solo el último fotograma disponible. No codificar ni capturar de nuevo para la vista previa. Si la GPU del segundo monitor es distinta, medir las transferencias. Reducir a 5 fps y después ocultar la miniatura antes de tocar la grabación. Mantener niveles y controles. Al pausar, borrar la miniatura. Comparar consumo con panel abierto, cerrado y sin miniatura.

Ejemplo de archivo elegido: Carreras · 2026-12-28 18-04 · Toma 001.mp4. Fijar el nombre al iniciar cada toma con fecha local de inicio y número dentro de la sesión. Al grabar un monitor, identificar el juego en primer plano de ese monitor antes de mostrar los mandos. La clasificación de app/src/games.rs es una pista, no proporciona por sí sola un nombre fiable. Usar nombre verificado del producto o alias explícito. Ante dudas, usar Pantalla. No renombrar al cambiar de aplicación. No incluir títulos, rutas, identificadores de usuario ni nombres de documentos.

Propuesta de biblioteca local: duración útil, resolución, códec efectivo, frecuencias reales por tramo, pistas, marcas, fotogramas perdidos y avisos de audio. No incrustar información privada adicional en el MP4. El nombre del juego será visible al compartir el archivo. Permitir nombres neutros y revisar también el nombre de carpeta.
