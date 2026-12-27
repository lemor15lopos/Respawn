# Respawn

Chat con servidores, canales, rangos, llamadas con cámara y pantalla compartida, y bots propios.

- **Web:** https://lemor15lopos.github.io/Respawn/
- **Windows y Android:** en [Releases](https://github.com/lemor15lopos/Respawn/releases/latest)
- **Haz tu propio bot:** [BOTS.md](BOTS.md)

| | Windows | Android | Web |
|---|---|---|---|
| Chat, servidores, archivos, notas de voz | Sí | Sí | Sí |
| Llamadas de voz | Sí | Sí | Sí |
| Ver cámaras y pantallas | Sí | Sí | Sí |
| Encender tu cámara o compartir pantalla | Sí | Aún no | Sí |
| Avisos con la app cerrada | Sí, en segundo plano | Sí, con un aviso fijo | No |

## RespawnIA y sus comandos

- **Hablarle:** `@bot_respawn` o `@RespawnIA` y tu pregunta.
- **Comandos:** escribe `/` y elige. `/ayuda` los enseña todos: dados, encuestas, sorteos, niveles, cumpleaños, recordatorios, avisos, silencios, expulsiones, tickets, roles con botones, `/resumen`, `/traducir` y más.
- **Voz:** `/tts entrar` lee en voz alta el chat del canal durante la llamada.
- **Mencionar personas:** escribe `@` y elige. `@todos` avisa a todo el canal; en los ajustes del servidor se puede dejar solo para moderadores.
- Se configura en el programa, en **Ajustes del servidor > Bot**.

## Base de datos (Supabase)
1. SQL Editor > pega TODO `base_de_datos/respawn.sql` > Run. Debe terminar con «Respawn está al día».
   No borra mensajes, usuarios ni servidores y se puede repetir.
2. Para el bot con IA, ejecuta después `activar_bot.sql`. Es privado: lleva la clave del bot y no está en GitHub.

Para una Respawn nueva: crea un proyecto en https://supabase.com, ejecuta `respawn.sql` y pon la Project URL y la clave
publishable en `config.js`. Nunca la `secret` ni la `service_role`.
La foto del bot es opcional: súbela al bucket `perfiles`, en la carpeta con su id, y pon la ruta en `avatar_path`.

## Compilar
El código está en `rust`. Se compila en Windows con Git Bash, Rust `stable-x86_64-pc-windows-gnullvm` y llvm-mingw en `%LOCALAPPDATA%\llvm-mingw`.

| Qué | Cómo |
|---|---|
| Programa de Windows | `bash compilar.sh build --release -p respawn` |
| APK (SDK 36 y NDK de Android) | `bash movil/crear_apk.sh` |
| Instalador (NSIS) | copia el `.exe` a `programa/Respawn.exe` y `makensis instalador/respawn.nsi` |
| Bot (cuenta gratuita de Cloudflare) | `cd bot`, `npx wrangler deploy` y `npx wrangler secret put BOT_KEY` |
| Pruebas (necesitan `playwright-core` y `@electric-sql/pglite`) | `MODULOS=ruta/node_modules bash probar.sh carpeta-de-salida` |

La firma del APK se crea en `rust/movil/firma`. **Guárdala y no la subas:** sin ella no se puede actualizar la app ya instalada.

## Llamadas que no conectan
Algunas redes, sobre todo de datos móviles, bloquean la conexión directa. En la web se arregla con un servidor TURN,
añadiendo en `config.js`, dentro de `window.CONFIG`:

    ice: [{urls:"stun:stun.l.google.com:19302"},
          {urls:"turn:SERVIDOR:3478", username:"USUARIO", credential:"CLAVE"}]

Lo que pongas en `config.js` lo puede ver cualquiera: usa una cuenta TURN con límite de gasto.
