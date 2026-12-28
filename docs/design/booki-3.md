# Booki 3.0 · Propuesta para revisión

La base incluye los ajustes de privacidad, automatizaciones, movimiento y materiales posteriores a 2.7.1. Los dos complementos siguientes son propuestas. No se han añadido binarios, descargas ni permisos.

## Cómo se integran

Pulso y Estudio se desarrollan en un segundo repositorio con dos paquetes opcionales. Cada pestaña aparece al activar su componente. Al instalar Pulso, ofrecer Estudio con una casilla desmarcada, su peso de descarga y espacio requerido. La biblioteca pertenece a Pulso. Estudio admite archivos locales y añade superposición por capas, versiones, limpieza asistida, portapapeles y cola de exportación. Recordar el último ajuste por proyecto. Permitir exportar horizontal y vertical en Full HD y QHD, con fondo desenfocado inicial al pasar a vertical. Se excluyen el modo tutorial y los destacados automáticos.

En Ajustes → Complementos, cada ficha muestra espacio, permisos, procedencia y una acción de instalación. Usar el catálogo de app/src/plugins.rs con artefactos propios por arquitectura, versión fija y SHA-256 fijado en la aplicación. Verificar también editor y firma antes de iniciar. Si falta una dependencia, explicarlo y mantener operativo el dock.

Booki dibuja las fichas, paneles y avisos con sus controles nativos. Reutilizar foco, teclado, escalado, cinco idiomas, contraste, transparencia y movimiento reducido. El trabajo pesado vive en procesos Rust independientes que se abren a petición y terminan al cerrar la tarea. Sin servicios residentes. Usar un canal local restringido al usuario y a la sesión, mensajes tipados con versión, tamaño limitado y sin comandos de shell. No incluir rutas privadas, títulos de ventanas, identificadores de dispositivos ni muestras de audio en diagnósticos, perfiles o copias.

## Grabadora

**Flujo propuesto**

1. Pulsar el pin Grabar. Elegir pantalla o ventana mediante el selector de Windows. Mostrar una vista previa local con el área exacta y si se incluye el puntero.
2. Elegir 1080p o 1440p (QHD), 30 o 60 fps. Empezar en 1080p30, SDR. Conservar proporciones con bandas si hace falta. Ofrecer tamaño original para evitar ampliar fuentes pequeñas.
3. Elegir audio del sistema, otra salida y micrófono de forma independiente. Cada fuente muestra nivel, volumen y silencio. Ninguna entrada de micrófono se activa por defecto. Permitir vídeo silencioso. Mostrar el dispositivo efectivo y evitar sumar dos veces la misma salida.
4. Mostrar carpeta, espacio libre y estimación. A 12 Mb/s más 192 kb/s de audio, una hora ocupa unos 5,5 GB decimales. Cuenta atrás opcional de tres segundos, cancelable.
5. La cápsula muestra tiempo, estado del micrófono, pausa y detener. Mantener un indicador visible durante la pausa. Ofrecer atajos configurables con detección de conflictos. Intentar excluir la cápsula de la grabación cuando Windows lo permita y avisar si aparece en la vista previa.
6. Al terminar, mostrar duración, archivo y acciones para reproducir o abrir carpeta. Guardar localmente, sin subir ni copiar al portapapeles automáticamente.

**Motor y límites**

- [Windows Graphics Capture](https://learn.microsoft.com/windows/uwp/audio-video-camera/screen-capture) entrega texturas D3D11. Escalar y convertir a NV12 en GPU. Probar el codificador H.264 de Media Foundation y la combinación exacta de tamaño y frecuencia antes de grabar. Si falla, ofrecer un perfil menor o CPU con aviso de consumo. Comprobar componentes multimedia en Windows N. No intentar capturar contenido protegido.
- [WASAPI loopback](https://learn.microsoft.com/windows/win32/coreaudio/loopback-recording) recoge lo que suena en una salida concreta. El modo predeterminado cubre esa salida, no todas las aplicaciones dirigidas a otros dispositivos. Añadir una segunda salida explícita y una entrada de micrófono. app/src/win/audio.rs gestiona volumen y app/src/win/capture.rs observa usos de cámara y micrófono. Falta implementar captura de muestras.
- Mezclar a 48 kHz con limitador, compensación de deriva por dispositivo y reloj común de audio y vídeo. Quitar las pausas de ambos relojes. Si se desconecta una fuente, sustituirla por silencio y avisar. Nunca cambiar de micrófono automáticamente. Detener al cerrar la ventana capturada o bloquear la sesión.
- Colas acotadas, descarte de fotogramas atrasados y aviso si el equipo no sostiene la frecuencia. Medir fps efectivos. Al perder la GPU o quedar poco espacio, cerrar de forma segura. Probar segmentos recuperables con H.264 y AAC, ensamblar MP4 sin recodificar y conservar los fragmentos hasta validar el resultado. Contabilizar el espacio temporal. No sobrescribir archivos.
- Dejar para otra fase selección por región, audio por aplicación, pistas separadas y cámara.

## Controladores

[DYDUŚ](https://github.com/xNexon501/dydus/tree/a40e05bf9d507703a5d7ba4dc501ede1964cfe9a) usa C# y declara GPL-3.0-or-later. Su selección considera identificadores, arquitectura, versión del sistema, prioridad y riesgo del dispositivo. Tiene módulos separados para fabricantes, catálogos, confianza y recuperación. Para mantener Booki bajo MIT, desarrollar de forma independiente con documentación de Windows. No traducir código ni reutilizar recursos de DYDUŚ.

**Primera entrega propuesta, solo diagnóstico**

1. Abrir Controladores → Revisar este equipo. Leer dispositivos presentes, proveedor, versión, fecha y estado mediante SetupAPI y Configuration Manager. No pedir elevación ni iniciar búsquedas al arrancar.
2. Una acción separada consulta [Windows Update Agent](https://learn.microsoft.com/windows/win32/wua_sdk/portal-client) con el origen configurado por Windows. Explicar que la consulta usa red y puede transmitir información del hardware. Respetar políticas empresariales y WSUS. Sin servicios de identificación de terceros.
3. Mostrar «Disponible en Windows Update», «Sin ofertas», «Sin comprobar» o «Requiere revisión». Distinguir error, equipo desconectado y ausencia de resultados. Una fecha más reciente no basta. Si la asociación es ambigua, omitir la recomendación.
4. Cada ficha compara proveedor y versión, explica el origen y permite abrir Windows Update. No instalar, eliminar ni modificar paquetes. En equipos de trabajo, indicar si lo administra la organización.

**Fase posterior sujeta a revisión**. Antes de instalar desde Booki habría que validar catálogo y firma, coincidencia de hardware, sistema y arquitectura, ofrecer una copia recuperable y comprobar si la restauración está disponible. Un punto de restauración no garantiza recuperación. Cualquier elevación se limitaría a un ejecutable firmado con acciones cerradas y confirmación por dispositivo. Excluir firmware, arranque, almacenamiento crítico y paquetes GPU modificados. Nunca elevar el dock completo.

## Orden de trabajo y criterios de aceptación

| Etapa | Prueba para avanzar |
| --- | --- |
| Base 3.0 | Migrar una copia sintética de 2.7.1, comprobar ajustes, restauración, cinco idiomas y materiales en dos equipos reales con transparencia, contraste y desenfoque alternados. |
| Grabadora mínima | 1080p30 con una salida, una hora reproducible, pausa y cierre correctos. Medir CPU, GPU, memoria, sincronía y tamaño. |
| Grabadora ampliada | Validar 1080p y 1440p a 30 y 60 fps con GPU integrada y dedicada, dos salidas, micrófono, Bluetooth, cambio de monitor, disco lleno y cierre inesperado. Objetivos propuestos de menos de 1 % de fotogramas perdidos y menos de 80 ms de desfase tras una hora. |
| Controladores | Comparar con Administrador de dispositivos y Windows Update en equipos domésticos y administrados, sin red y con permisos estándar. Verificar que no se instala nada. |
| Distribución | Comprobar instalación y desinstalación, rechazo de paquetes alterados, ausencia de procesos en reposo y que se conservan los vídeos. Actualizar capturas, métricas, fecha y notas solo con funciones verificadas. |

Decisiones para revisar juntos: usar 2560 × 1440 como «2K» o añadir 2048 × 1080, ofrecer pistas independientes desde la primera versión y mantener el diagnóstico sin instalación directa.

## Pulso · Grabación desde el dock

Las [decisiones de sesión](pulso-sesion.md) concretan el uso de pausa, corte, repetición y mandos en otro monitor.

Nombre de trabajo para el widget. Un círculo coral dentro de un marco de captura identifica la acción. El contador permanece fijo y cambia a dos barras al pausar. Una transición de 160 ms conserva la posición de los mandos principales. Con movimiento reducido, cambiar de vista al instante. Usar texto e iconos además del color.

**Dos vistas de una sesión**. Al iniciar, el mismo dock puede pasar automáticamente a Mandos. Un botón anclado o un atajo configurable alterna con los pines habituales sin cambiar el foco del juego, rehacer la captura ni reiniciar el contador. Conservar el orden y desplazamiento de los pines. Tiempo, pausa y detener quedan accesibles en ambas vistas. En espacios pequeños, los secundarios pasan a un menú. Permitir ocultar, reordenar y restablecer micrófono, niveles, marca, cámara, carpeta y estadísticas por perfil. No mover detener cuando aparecen alertas. Al finalizar, volver al dock anterior.

**Origen de vídeo**. Juego selecciona la ventana del juego en primer plano antes de abrir los mandos. Programa agrupa ventanas por aplicación y permite elegir una concreta. Ventana fija la selección y pantalla selecciona un monitor. Región recorta una zona con corrección de DPI. Usar Windows Graphics Capture sin inyección en juegos. Probar pantalla completa exclusiva y equipos con dos GPU. Si se pierde la fuente, pausar o finalizar y pedir una nueva selección. Nunca pasar automáticamente a escritorio completo. Audio por aplicación requiere comprobar compatibilidad con captura por árbol de procesos y evitar duplicarlo con la mezcla general.

**Visibilidad**. Booki ya inicia con capture_visible en falso, pero set_capture_visible descarta el resultado de Windows. Comprobar [SetWindowDisplayAffinity](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity) en cada ventana propia, incluidas las que aparecen durante la sesión. Excluir Booki del vídeo por defecto. Ofrecer además ocultación local y control mediante atajos y bandeja. Verificar con la vista previa del motor real. Si falla, advertir antes de empezar y ofrecer captura de ventana u ocultación local. No prometer exclusión universal. Al finalizar o cancelar, restaurar las preferencias previas sin escribir excepciones temporales en la configuración.

### Ajustes → Grabación → Archivos

- Selector de carpeta de Windows, abrir carpeta, restablecer y preguntar al terminar. Empezar en la carpeta conocida Vídeos de Windows, subcarpeta Booki. Permitir cambiar destino por sesión. Recordar preferencias locales por perfil, sin sincronizar rutas.
- Organización por sesión, por fecha, programa o juego, programa y fecha, o proyecto. Mostrar una ruta de ejemplo actualizada al editar. Por privacidad, usar fecha por defecto y nunca títulos de ventanas, nombres de usuario ni direcciones web. Para organización por programa, mostrar el nombre de aplicación resuelto y permitir un alias.
- Ejemplo con alias y fecha, Vídeos/Booki/Carreras/2026-12-28/Partida 18-04-09/Partida · 2026-12-28 18-04 · Toma 001.mp4. Fijar fecha y hora local al empezar, incluso si cruza medianoche. Validar nombres reservados, caracteres, longitud y que los componentes no permitan salir del destino. Crear de forma exclusiva y añadir (2), (3) si hay colisión.
- Comprobar escritura, espacio y disponibilidad antes de iniciar y durante la sesión. Identificar destinos de red o sincronizados cuando sea posible. Si desaparece la unidad o se cancela la exportación, conservar el original recuperable y ofrecer otro destino. Al mover entre unidades, verificar la copia antes de retirar el temporal. No borrar vídeos anteriores para ganar espacio.
- Separar originales, proyectos editables y exportaciones. La edición produce una copia. Historial local opcional, con acciones separadas para quitar de la lista y borrar del disco. Comprobar permisos denegados, rutas Unicode, unidad extraíble, conflictos simultáneos y disco lleno.

### Perfiles y formatos

| Perfil | Vídeo | Audio y controles |
| --- | --- | --- |
| General | H.264 por hardware, MP4, 1080p30 | AAC-LC estéreo a 48 kHz y 192 kb/s. Destino y pausa. |
| Juego | 60 fps si la prueba lo permite, 1080p o 1440p | Salida del PC, micrófono opcional, marca y fotogramas perdidos. Sin efectos de cursor. |
| Archivo compacto | AV1 o HEVC por hardware tras validar reproducción | AAC para compatibilidad. Evaluar Opus en MKV si se admite ese contenedor. |

H.265 es HEVC. AV1 puede ahorrar espacio a calidad comparable, pero no garantiza menor uso de GPU ni menor latencia. Detectar codificadores disponibles en cada adaptador, incluidos NVENC, Intel Quick Sync y AMD AMF mediante las interfaces disponibles. Tener decodificación no implica codificación. Verificar el contenedor, el editor de destino y la aceleración real. Medir texto legible, movimiento, tamaño, consumo, latencia y percentil 99 del tiempo por fotograma del juego frente a jugar sin grabar. Evitar AV1 por CPU como cambio automático. Omitir la pista de audio si no se eligieron fuentes.

### Referencias revisadas

- [OBS 33.0.3](https://github.com/obsproject/obs-studio/blob/33.0.3/plugins/obs-nvenc/nvenc.c) selecciona H.264, HEVC y AV1 en NVENC. Su [captura WASAPI](https://github.com/obsproject/obs-studio/blob/33.0.3/plugins/win-wasapi/win-wasapi.cpp) contempla el árbol de procesos. Comparar sincronía y pérdida de fotogramas.
- [ShareX 22.5](https://github.com/ShareX/ShareX/blob/v22.5.0/ShareX/Presentation/ScreenRecording/ScreenRecorderBarSettings.cs) separa la configuración de su barra de grabación. [Cap 0.7.1](https://github.com/CapSoftware/Cap/tree/cap-v0.7.1/crates/recording/src) ofrece una referencia de organización del motor Rust y sus mediciones.
- [Recordly 2.0](https://github.com/webadderallorg/Recordly/tree/v2.0.0) incorpora marcadores, sugerencias de zoom, cursor, anotaciones, fondos, cámara reposicionable y subtítulos locales. Inspiración funcional, sin copiar código AGPL ni recursos. Para Pulso priorizar marcas temporales, recorte, silencios y máscaras manuales de privacidad. Después, zoom editable y subtítulos locales opcionales. Guardar eventos del cursor solo con consentimiento, dentro del área capturada y fuera de las pausas. No registrar teclas ni texto escrito. Conservar el original y avisar de que una máscara aplicada al exportar no censura el original.
