# Haz tu propio bot

En tu servidor: **Ajustes > Bots > Crear bot**. Hay tres formas de usarlo, y se pueden mezclar.

## 1. Órdenes, sin programar
Una por línea. `{usuario}` se cambia por quien la escribe.

    !hola = ¡Hola, {usuario}!
    !normas = Respeto, nada de spam y a jugar

Si una orden de tu bot empieza por `/` y se llama igual que un comando de RespawnIA, manda la de tu bot.

## 2. Con IA
Marca «Contestar con IA», describe su personalidad y menciónalo: `@tubot ¿qué juego me recomiendas?`
Cada bot contesta como mucho 60 veces al día.

## 3. Programado por ti
Crea un token en los ajustes del bot. **No lo compartas ni lo subas a internet**: quien lo tenga puede escribir como tu bot.

| Función | Datos | Qué hace |
|---|---|---|
| `bot_info` | `token` | Su servidor y los canales que ve |
| `bot_read` | `token`, `channel`, `after` | Hasta 50 mensajes posteriores al número `after` |
| `bot_send` | `token`, `channel`, `content` | Escribe un mensaje (como mucho 30 por minuto) |

Se llaman con POST a `URL/rest/v1/rpc/FUNCION`, con la cabecera `apikey`. La URL y la `key` están en `config.js`.

Ejemplo completo para Node.js 18 o superior. Guárdalo como `bot.mjs` y ejecuta `node bot.mjs`:

```js
const URL_ = "LA_URL_DE_CONFIG_JS", KEY = "LA_KEY_DE_CONFIG_JS", token = process.env.TOKEN;
const api = async (f, datos) => {
  const r = await fetch(`${URL_}/rest/v1/rpc/${f}`, { method: "POST", headers: { apikey: KEY, "Content-Type": "application/json" }, body: JSON.stringify({ token, ...datos }) });
  const v = await r.json();
  if (!r.ok) throw new Error(v.message);
  return v;
};
const { channels } = await api("bot_info", {});
const channel = channels[0].id;
let after = (await api("bot_read", { channel })).at(-1)?.id ?? 0;
setInterval(async () => {
  try {
    for (const m of await api("bot_read", { channel, after })) {
      after = m.id;
      if (!m.bot && m.content === "!dado") await api("bot_send", { channel, content: `🎲 @${m.author} ha sacado un ${1 + Math.floor(Math.random() * 6)}` });
    }
  } catch (e) { console.error(e.message); }
}, 3000);
```
