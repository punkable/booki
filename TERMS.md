# Terms of use and plugin notice

[Español](#términos-de-uso-y-aviso-sobre-complementos)

These terms explain what Booki is, what it does and does not do, and who is responsible for what. They are written in plain language and do not replace the [MIT license](LICENSE), which governs the code. They are not legal advice.

## 1. Booki is open-source software provided as is

Booki is free, open-source software under the MIT license. Anyone can read, audit, modify and redistribute its code under that license. It is provided **"as is", without warranty of any kind**. The authors and contributors are not liable for any claim, damage or loss arising from its use, as stated in the license.

Booki has no accounts, no telemetry and no servers of its own. See [Privacy](README.md#privacy-and-your-data).

## 2. Plugins are optional third-party tools that you choose to install

Booki can offer to download a few independent, publicly available open-source tools (for example yt-dlp, FFmpeg, gallery-dl, HeadsetControl, rclone, OpenRGB and LibreHardwareMonitor). About these plugins:

- **Nothing is installed unless you press the button to install it.** Booki ships none of them and none is required.
- They are **not part of Booki**. They are separate programs made by their own authors and licensed under their own terms (GPL, MIT, Unlicense and others), which Settings shows before you install. Booki does not modify them and does not link their code.
- Booki downloads each one **from its official publisher's release page** and checks it against a SHA-256 checksum pinned in Booki's source before saving it in its own folder (`%LOCALAPPDATA%\Booki\plugins`). Removing a plugin deletes that folder.
- Booki's authors do not develop, control, endorse or take responsibility for these tools, their output or the services they connect to.

## 3. You are responsible for how you use them

Tools such as yt-dlp, FFmpeg and gallery-dl are general-purpose and widely used for lawful purposes: saving your own uploads, content under free licenses, public-domain works, material you have permission to keep, archiving and accessibility.

By installing and using a plugin you agree that:

- You will use it **only for content you have the right to download or save**, and in compliance with the laws of your country, copyright, and the terms of service of the websites involved.
- **Booki does not encourage, promote or facilitate copyright infringement** or any other unlawful use. It acts only on links you deliberately drop or paste, one at a time. It runs no background or bulk downloads, hosts no content and indexes no sources.
- Booki does not include or enable any feature to **circumvent DRM** or other technical protection measures, and must not be used for that.
- You are solely responsible for the content you choose to download and for what you do with it.

## 4. Optional connections to other services

**AI usage widget.** It only reads the local records that Claude Code, Codex and OpenCode already write on your PC (token counts, timestamps and, for Codex, its plan percentages). Booki never reads, uses, stores or sends the sign-ins, tokens or keys of those tools, and keeps no message content. Unless you connect the Assistant, it makes no network request.

**Weather** uses Open-Meteo, and only after you choose a city.

**Assistant (optional, off until you connect it).** It uses your own OpenCode Go plan and the key you give it:

- **You decide.** The buttons under **Do it now** (tidy, group, fix…) work on your PC, without any AI, key or connection; they can be undone, and they ask before anything leaves your dock. What you write in your own words goes to the AI: nothing is sent until you ask for something, or once a week if you turn on **Let the Assistant think about it** (off until you do; it sends the same as a question of yours and spends the same), and nothing it proposes changes your dock, notes, tasks or settings until you accept it (only opening an app you ask for is done at once). It cannot change what is about privacy, the clipboard, keys or plugins. The conversation stays in memory while Booki runs and is never written to disk. **What it remembers of you** (up to twelve short lines you told it, such as where you like your games) and what kind of app each one is are kept encrypted on your PC; the lines go with what you ask next. You see each one when it is learned and can take it out in Settings › Assistant; **Reset** erases them all. An AI can be wrong: read what it proposes before applying it.
- **What is sent when you ask:** your request and the conversation so far, the names and kinds of what is on your dock, the names of the apps you use most and of those your request names, which ones you use most or not at all (only while Learning is on), which are missing or there twice, which widgets you do not have, the names of your profiles, how the dock looks, what it remembers of you, whether you accepted its last proposals, and the date and time. If the answer changes nothing, Booki asks once more by itself, up to three requests in all. If a request needs the names of your other installed apps, Booki asks you first. Settings › Assistant › **What is sent when you ask for something** shows it as it goes, also before connecting. Names you gave to groups, folders or pins are part of it.
- **Its help in the rest of Booki** (each can be turned off in Settings › Assistant) sends something only when you press what says so, and only this: in the launcher, the phrase you wrote with the names of Booki's settings and the hour; in the clipboard, the one text you choose to sum up, translate, correct or explain; in your day, what you have just written to be put apart into tasks. A text marked private, or that looks like a key or a password, is not sent. What it understands or writes is shown before anything is done with it, or can be undone.
- **What is never sent:** paths, files, notes, the tasks you had, the rest of the clipboard, notifications, window titles, browsing or anything you do inside your apps.
- **Who receives it:** OpenCode and the provider of the chosen model. Booki has no server in between and its authors receive nothing. [OpenCode's terms and privacy policy](https://opencode.ai/docs/go/) and the provider's apply. OpenCode says Go is designed for coding agents and watches for abuse; your plan and its limits are between you and OpenCode.
- **Models.** Booki offers only models that, according to OpenCode, neither keep what they are sent nor train with it. That is OpenCode's statement: Booki cannot verify or guarantee it. Models processed **outside Europe and the United States** (such as DeepSeek Flash, DeepSeek Pro and LongCat) stay out until you allow them after a warning. Do not allow them if your work or your country's law does not let that data leave.
- **Your key** is encrypted for your Windows user before it is kept in Windows Credential Manager, so tools that list credentials find no key to read. It stays outside Booki's settings, backups, profiles, clipboard history, diagnostics and logs. Once connected it is taken off the clipboard and its history, and text that looks like a key is never sent in the conversation. It is sent only to `opencode.ai`, encrypted, and only if it is written like an OpenCode key. No program can protect it from malware that already runs as you: use a “Models only” key made just for Booki, which gives no access to your account or payments. **Disconnect** in Settings, **Reset**, or choosing **Delete app data** when uninstalling, erases it from your PC; to cancel it for good, revoke it in OpenCode.
- **The conversation** lives in memory while Settings is open and is never written to disk by Booki.

Each service's own terms apply to your use of it.

## 5. Trademarks

Names and logos such as Windows, Claude, ChatGPT, OpenAI, OpenCode, DeepSeek, YouTube, Logitech and SteelSeries belong to their respective owners. They appear only to identify the service or device. Booki is not affiliated with, sponsored by or endorsed by any of them.

## 6. Changes

These terms may be updated with new releases. The current version is always the one in this repository.

---

# Términos de uso y aviso sobre complementos

Estos términos explican qué es Booki, qué hace y qué no, y quién responde de qué. Están escritos en lenguaje claro y no sustituyen a la [licencia MIT](LICENSE), que rige el código. No son asesoría legal.

## 1. Booki es software de código abierto que se ofrece tal cual

Booki es software libre y de código abierto bajo la licencia MIT. Cualquiera puede leer, auditar, modificar y redistribuir su código según esa licencia. Se ofrece **«tal cual», sin garantía de ningún tipo**. Los autores y colaboradores no responden de reclamaciones, daños o pérdidas derivados de su uso, según indica la licencia.

Booki no tiene cuentas, ni telemetría, ni servidores propios. Consulta [Privacidad](README.md#privacy-and-your-data).

## 2. Los complementos son herramientas de terceros que tú decides instalar

Booki puede ofrecer descargar algunas herramientas de código abierto independientes y públicas (por ejemplo yt-dlp, FFmpeg, gallery-dl, HeadsetControl, rclone, OpenRGB y LibreHardwareMonitor). Sobre estos complementos:

- **No se instala nada si no pulsas el botón para instalarlo.** Booki no incluye ninguno y ninguno es obligatorio.
- **No forman parte de Booki.** Son programas aparte, hechos por sus propios autores y con sus propias licencias (GPL, MIT, Unlicense y otras), que Ajustes muestra antes de instalarlos. Booki no los modifica ni enlaza su código.
- Booki descarga cada uno **desde la página de versiones oficial de quien lo publica** y lo comprueba con una suma SHA-256 fijada en el código de Booki antes de guardarlo en su propia carpeta (`%LOCALAPPDATA%\Booki\plugins`). Quitar un complemento borra esa carpeta.
- Los autores de Booki no desarrollan, controlan ni avalan estas herramientas, ni responden de ellas, de lo que producen ni de los servicios a los que se conectan.

## 3. Tú eres responsable de cómo los usas

Herramientas como yt-dlp, FFmpeg y gallery-dl son de uso general y se usan ampliamente con fines legítimos: guardar tus propias publicaciones, contenido con licencias libres, obras de dominio público, material que tienes permiso para conservar, archivo y accesibilidad.

Al instalar y usar un complemento aceptas que:

- Lo usarás **solo con contenido que tengas derecho a descargar o guardar**, cumpliendo las leyes de tu país, los derechos de autor y las condiciones de uso de los sitios web implicados.
- **Booki no incita, promueve ni facilita la infracción de derechos de autor** ni ningún otro uso ilícito. Solo actúa sobre enlaces que sueltas o pegas a propósito, de uno en uno. No hace descargas en segundo plano ni masivas, no aloja contenido y no indexa fuentes.
- Booki no incluye ni habilita ninguna función para **eludir DRM** u otras medidas técnicas de protección, y no debe usarse para ello.
- Eres el único responsable del contenido que eliges descargar y de lo que hagas con él.

## 4. Conexiones opcionales con otros servicios

**Widget de uso de IA.** Solo lee los registros locales que Claude Code, Codex y OpenCode ya escriben en tu PC (recuentos de tokens, horas y, en Codex, los porcentajes de su plan). Booki nunca lee, usa, guarda ni envía los inicios de sesión, tokens o claves de esas herramientas, y no conserva el contenido de los mensajes. Si no conectas el Asistente, no hace ninguna petición de red.

**El tiempo** usa Open-Meteo, y solo después de que eliges una ciudad.

**Asistente (opcional, apagado hasta que lo conectas).** Usa tu propio plan OpenCode Go y la clave que le das:

- **Decides tú.** Los botones de **Hazlo ahora** (ordenar, agrupar, arreglar…) funcionan en tu PC, sin IA, clave ni conexión; se pueden deshacer y preguntan antes de quitar algo de tu dock. Lo que escribes con tus palabras va a la IA: no se envía nada hasta que pides algo, o una vez a la semana si activas **Que lo piense el Asistente** (apagado hasta que lo enciendes; envía lo mismo que una pregunta tuya y gasta lo mismo), y nada de lo que propone cambia tu dock, notas, tareas ni ajustes hasta que lo aceptas (solo abrir una app que pides se hace al momento). No puede cambiar lo que afecta a la privacidad, el portapapeles, las claves ni los complementos. La conversación se queda en la memoria mientras Booki funciona y nunca se escribe en el disco. **Lo que recuerda de ti** (hasta doce frases cortas que le has dicho, como dónde te gustan los juegos) y qué tipo de app es cada una se guardan cifrados en tu PC; esas frases acompañan a lo que pides después. Ves cada una cuando la aprende y puedes quitarla en Ajustes › Asistente; **Restablecer** las borra todas. Una IA puede equivocarse: lee lo que propone antes de aplicarlo.
- **Qué se envía al pedir algo:** tu petición y la conversación hasta ese momento, los nombres y tipos de lo que hay en tu dock, los nombres de las apps que más usas y de las que nombre tu petición, cuáles usas más o no usas (solo con Aprendizaje activado), cuáles ya no están o están repetidas, qué widgets no tienes, los nombres de tus perfiles, el aspecto del dock, lo que recuerda de ti, si aceptaste sus últimas propuestas y la fecha y hora. Si la respuesta no cambia nada, Booki insiste por sí solo, hasta tres peticiones en total. Si una petición necesita los nombres del resto de tus apps instaladas, Booki te lo pregunta antes. En Ajustes › Asistente › **Qué se envía cuando pides algo** lo ves tal como sale, también antes de conectar. Los nombres que hayas puesto a grupos, carpetas o elementos forman parte de ello.
- **Su ayuda en el resto de Booki** (cada una se apaga en Ajustes › Asistente) solo envía algo cuando pulsas lo que lo dice, y solo esto: en el buscador, la frase que escribiste con los nombres de los ajustes de Booki y la hora; en el portapapeles, el texto que eliges resumir, traducir, corregir o explicar; en Tu día, lo que acabas de escribir para separarlo en tareas. Un texto marcado como privado, o que parezca una clave o contraseña, no se envía. Lo que entiende o escribe se ve antes de hacer nada con ello, o se puede deshacer.
- **Qué no se envía nunca:** rutas, archivos, notas, las tareas que ya tenías, el resto del portapapeles, notificaciones, títulos de ventanas, navegación ni nada de lo que haces dentro de tus apps.
- **Quién lo recibe:** OpenCode y quien ofrece el modelo elegido. Booki no tiene ningún servidor en medio y sus autores no reciben nada. Se aplican [las condiciones y la privacidad de OpenCode](https://opencode.ai/docs/go/) y las del proveedor. OpenCode dice que Go está pensado para agentes de programación y que vigila los abusos; tu plan y sus límites son entre OpenCode y tú.
- **Modelos.** Booki solo ofrece modelos que, según OpenCode, ni guardan lo que reciben ni entrenan con ello. Eso lo declara OpenCode: Booki no puede comprobarlo ni garantizarlo. Los modelos que se procesan **fuera de Europa y Estados Unidos** (como DeepSeek Flash, DeepSeek Pro y LongCat) quedan fuera hasta que los permites tras un aviso. No los permitas si tu trabajo o la ley de tu país no dejan que esos datos salgan.
- **Tu clave** se cifra para tu usuario de Windows antes de guardarla en el Administrador de credenciales, así que las herramientas que listan credenciales no encuentran ninguna clave que leer. Queda fuera de los ajustes, copias, perfiles, historial del portapapeles, diagnósticos y registros de Booki. Al conectar se quita del portapapeles y de su historial, y un texto que parezca una clave nunca se envía en la conversación. Solo se envía a `opencode.ai`, cifrada, y solo si está escrita como una clave de OpenCode. Ningún programa puede protegerla de un virus que ya funcione con tu usuario: usa una clave «Models only» hecha solo para Booki, que no da acceso a tu cuenta ni a tus pagos. **Desconectar** en Ajustes, **Restablecer**, o borrar también los datos al desinstalar, la elimina de tu PC; para anularla del todo, anúlala en OpenCode.
- **La conversación** vive en memoria mientras Ajustes está abierto y Booki nunca la escribe en el disco.

Al usar cada servicio se aplican sus propias condiciones.

## 5. Marcas

Nombres y logotipos como Windows, Claude, ChatGPT, OpenAI, OpenCode, DeepSeek, YouTube, Logitech y SteelSeries pertenecen a sus respectivos dueños. Aparecen solo para identificar el servicio o el dispositivo. Booki no está afiliado a ninguno de ellos ni cuenta con su patrocinio o aval.

## 6. Cambios

Estos términos pueden actualizarse con nuevas versiones. La versión vigente es siempre la de este repositorio.
