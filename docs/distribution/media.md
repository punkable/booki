# Actualizaciones de Pulso y Estudio

Booki 3.0.0 admite el protocolo multimedia 1. Pulso y Estudio se actualizan por separado desde sus páginas en Ajustes. El botón solicita la última versión estable de ese complemento. Los procesos abiertos conservan su ejecutable hasta cerrarse. FFmpeg permanece en el catálogo de Booki.

## Preparar una versión independiente

1. Revisa el cambio en el repositorio booki-pulso, sus pruebas de Windows y el número de versión del workspace. Cada versión de binario debe tener un número nuevo.
2. Ejecuta «Prepare signed media components» desde main de Booki con el SHA de 40 caracteres revisado en main de booki-pulso. Compila x64 y ARM64 en una máquina sin clave de firma. Otro trabajo firma los manifiestos con el firmante del actualizador de Booki. El flujo solo prepara un artefacto.
3. Verifica los componentes en equipos de prueba. El artefacto contiene dos ejecutables por arquitectura, los cuatro manifiestos y sus cuatro firmas. La firma del manifiesto no equivale a Authenticode.
4. Cuando se apruebe la publicación, adjunta los doce archivos sin comprimir a la versión estable vX.Y.Z del repositorio punkable/booki-pulso, sobre el commit revisado. Nunca reemplaces los binarios de una etiqueta existente. Una publicación preliminar de GitHub queda fuera del canal estable.
5. Comprueba instalación, cierre y reapertura desde el dock, actualización con un proyecto guardado y restauración. Conserva las versiones anteriores para que los enlaces fijos sigan funcionando.

## Compatibilidad

Cada manifiesto booki-{pulso,estudio}-windows-{x64,arm64}-v1.json identifica el producto, arquitectura, versión, versión mínima de Booki, protocolo, longitud y SHA-256. Booki comprueba su firma .sig antes de interpretar el contenido. La URL se deriva del repositorio fijo y la versión validada. Tras comprobar el binario se ejecuta --booki-protocol. Solo se cambia el registro local si la respuesta coincide. Se conservan los archivos de la versión anterior. Un proceso iniciado vuelve a comprobar el manifiesto y el ejecutable sin red.

Mantén el protocolo 1 para mejoras internas compatibles. Si el dock necesita comandos o permisos nuevos, conserva los manifiestos v1 compatibles en la última versión y publica el protocolo siguiente por separado. Los proyectos, ajustes, grabaciones y cachés viven fuera de la carpeta de ejecutables.
