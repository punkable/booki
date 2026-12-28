# Preparar cada actualización

No publicar desde Booki Dev: con `BOOKI_EDITION=dev` (o `scripts/package.mjs --dev`) usa identificador, datos e icono propios.

## Revisión antes de subir cambios

Activa los controles locales con `git config --local core.hooksPath .githooks` si el repositorio no usa otros hooks. Revisa el texto de una solicitud de cambios antes de crearla con `node scripts/check-publication.mjs --message archivo.txt`. El control de CI ocurre después de que GitHub recibe el texto. Comprueba también las imágenes y vídeos a simple vista. Los controles automáticos no leen el texto de los píxeles.

Las mediciones con la edición oficial se ejecutan en máquinas desechables de GitHub con `edition: booki`. Los scripts sustituyen la configuración de prueba. No los ejecutes en tu PC de uso diario.

## Pasos

1. Misma versión en `package.json`, `package-lock.json`, `app/Cargo.toml` y `app/Cargo.lock` (`npm run check:versions`).
2. Actualizar `currentRelease()` en `data/release-notes.js`, sus textos en los cinco idiomas y `docs/releases/v<VERSION>.md`. Describir solo lo comprobado.
3. `npm run check:all`; en `app/`: `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` y `cargo test --locked --lib`.
4. En GitHub, el flujo CI con `measure`: `bar`, `panels`, `prefs`, `stress`, `wild` e `install`. Este último instala la versión publicada, la actualiza con el instalador nuevo y la quita.
5. Fotos: `measure: readme` las saca de Booki en Windows; `python tools/presentation/clips.py <carpeta>` y `node tools/presentation/pictures.mjs <carpeta>` las preparan y apunta en `docs/presentation/release-captures.json`.
6. `npm run release:prepare` pone al día los bloques del README y lo comprueba todo.
7. Publicar solo cuando el usuario dé por lista la actualización.

## Certificado de Windows (SignPath Foundation)

Apagado mientras el repositorio no tenga la variable `SIGNPATH_ORGANIZATION_ID`: sin ella se publica como siempre. Cuando acepten a Booki:

1. En SignPath: proyecto `booki`, política `release-signing` y dos configuraciones, `programs` e `installers`, con los archivos de `docs/distribution/signpath/`. Enlazar el sistema de compilación GitHub.com e instalar su aplicación de GitHub en el repositorio.
2. En GitHub: secreto `SIGNPATH_API_TOKEN` y variable `SIGNPATH_ORGANIZATION_ID`.
3. Poner al día `docs/CODE_SIGNING.md` y el README con la frase que piden: «Free code signing provided by SignPath.io, certificate by SignPath Foundation».
4. Cada publicación espera dos aprobaciones a mano en SignPath: la de los programas y la de los instaladores.

La medida `sign` del flujo CI recorre ese camino en Windows con un certificado de prueba.

## Qué no puede cambiar

Quien tiene una versión anterior pide `latest.json`, comprueba la firma con la clave de `app/src/host/renew.rs` y abre el instalador con `/S /UPDATE /R /ARGS /D=carpeta`. El instalador nuevo tiene que entenderlo siempre. La clave de firma está en los secretos del repositorio (`TAURI_SIGNING_PRIVATE_KEY`, por la herramienta que la creó); de `@tauri-apps/cli` solo se usa su firmador.
