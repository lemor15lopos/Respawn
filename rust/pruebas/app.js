const { spawn } = require("child_process"), fs = require("fs"), path = require("path"), http = require("http");
const [, , EXE, SALIDA] = process.argv, PUERTO = 54999;
const espera = ms => new Promise(r => setTimeout(r, ms));
const hijos = [];
let bien = 0, mal = 0;
const ver = (t, v, x) => { v ? bien++ : mal++; console.log((v ? "  ok   " : "  MAL  ") + t + (v || x === undefined ? "" : "  " + JSON.stringify(x))); };
const sql = (q, p = []) => new Promise((res, rej) => {
  const r = http.request({ port: PUERTO, host: "127.0.0.1", path: "/prueba/sql", method: "POST" }, x => { let t = ""; x.on("data", c => t += c).on("end", () => { const o = JSON.parse(t); x.statusCode === 200 ? res(o) : rej(new Error(o.message)); }); });
  r.on("error", rej); r.end(JSON.stringify({ q, p }));
});

class App {
  constructor(n, i) {
    this.n = n; this.cola = []; this.datos = path.join(SALIDA, n);
    this.p = spawn(EXE, [], { env: { ...process.env, RESPAWN_URL: "http://127.0.0.1:" + PUERTO, RESPAWN_DATOS: this.datos, RESPAWN_PUERTO: String(47660 + i), SLINT_BACKEND: "winit-software" } });
    hijos.push(this.p);
    let b = "";
    this.p.stdout.on("data", c => { b += c; let k; while ((k = b.indexOf("\n")) >= 0) { this.cola.shift()?.(b.slice(0, k).trim()); b = b.slice(k + 1); } });
    this.p.stderr.on("data", c => console.log(`[${n}] ${String(c).trim()}`));
    this.p.on("exit", c => { this.fin = c; this.cola.splice(0).forEach(f => f("cerrado " + c)); });
  }
  di(l) { return new Promise((res, rej) => { if (this.fin !== undefined) return rej(new Error(this.n + " cerrado " + this.fin)); this.cola.push(r => /^(mal|cerrado)/.test(r) ? rej(new Error(`${this.n}: ${r}`)) : res(r)); this.p.stdin.write(l + "\n"); }); }
  async ver() { return JSON.parse(await this.di("ver")); }
  async hasta(t, f, ms = 5000) {
    const fin = Date.now() + ms; let v;
    do { v = await this.ver(); if (f(v)) { ver(t, true); return v; } await espera(80); } while (Date.now() < fin);
    ver(t, false, { aviso: v.aviso, error: v.error, pantalla: v.pantalla, lista: v.lista, mensajes: v.mensajes.slice(-4), dialogo: v.dialogo && v.dialogoTitulo, pista: v.pista });
    return v;
  }
  foto(n) { return this.di("foto " + path.join(SALIDA, n + ".png")); }
  async formulario(abrir, campos, boton) {
    await this.di("cerrar"); await this.di("pulsar " + abrir);
    const primero = Object.keys(campos)[0];
    for (let i = 0; i < 60 && !(v => v.dialogo && v.campos.some(c => c.split("|")[1] === (primero || boton)))(await this.ver()); i++) await espera(50);
    for (const [k, v] of Object.entries(campos)) await this.di(`campo ${k}=${v}`);
    await this.di("pulsar " + boton);
  }
}

(async () => {
  fs.rmSync(SALIDA, { recursive: true, force: true }); fs.mkdirSync(SALIDA, { recursive: true });
  const s = spawn(process.execPath, [path.join(__dirname, "servidor.js")], { env: { ...process.env, PUERTO } }); hijos.push(s);
  s.stderr.on("data", c => console.log("[servidor] " + c));
  await new Promise(r => s.stdout.on("data", c => String(c).includes("listo") ? r() : console.log("[servidor] " + c)));

  const ana = new App("ana", 0), bru = new App("bru", 1);
  await ana.hasta("pantalla de entrada", v => v.pantalla === "entrada", 8000);
  await ana.foto("1-entrada");
  await ana.di("entrar ana@x.es mala"); await ana.hasta("contraseña mala", v => v.error === "Correo o contraseña incorrectos");
  await ana.di("entrar ana@x.es clave123"); await bru.di("entrar bru@x.es clave123");
  await ana.hasta("ana entra", v => v.pantalla === "app"); await bru.hasta("bru entra", v => v.pantalla === "app");

  await ana.formulario("abrir:amigo", { usuario: "bru" }, "buscar");
  await bru.hasta("llega la solicitud", v => v.lista.some(x => x.startsWith("ana")));
  await bru.di("fila ana"); const f = await bru.hasta("ficha con aceptar", v => v.campos.some(c => c.includes("Aceptar")));
  await bru.di("pulsar " + f.campos.find(c => c.includes("Aceptar")).split("|")[1]);
  await ana.hasta("amigos y en línea", v => v.lista.includes("bru*"));
  await ana.di("fila bru"); await ana.hasta("abre el privado", v => v.titulo === "bru");
  await ana.di("talla 1180 760");
  await ana.di("clic 700 712"); await ana.di("texto ¡Hola, ñandú!"); await ana.di("intro");
  await ana.hasta("escribe con el teclado y envía", v => v.mensajes.join() === "ana: ¡Hola, ñandú!" && v.borrador === "");
  await bru.hasta("bru lo recibe sin leer", v => v.lista.some(x => x === "ana*(1)"));
  await espera(300); ver("aviso con la ventana en segundo plano", fs.existsSync(path.join(bru.datos, "aviso.txt")) && fs.readFileSync(path.join(bru.datos, "aviso.txt"), "utf8") === "ana\n¡Hola, ñandú!");

  await ana.di("fila bru"); await ana.hasta("se puede llamar", v => v.puedeLlamar); await ana.di("llamada entrar");
  await bru.hasta("suena la llamada", v => v.entrante === "ana", 8000); await espera(200); ver("aviso de llamada", fs.readFileSync(path.join(bru.datos, "aviso.txt"), "utf8") === "ana\n📞 Te está llamando"); await bru.foto("6-entrante"); await bru.di("llamada contestar");
  await ana.hasta("ana oye a bru", v => v.llamada === "En llamada" && v.hablantes.includes("bru+!"), 12000); await bru.hasta("bru oye a ana", v => v.hablantes.includes("ana+!"), 12000);
  await bru.di("llamada cam"); await ana.hasta("ana ve la cámara de bru", v => v.videos.length === 1 && /^bru \d{3}/.test(v.videos[0]), 12000); await bru.hasta("bru se ve a sí mismo", v => v.videos.some(x => /^Tú \d{3}/.test(x)));
  await ana.di("llamada pan"); await ana.hasta("ana ve lo que transmite", v => v.videos.some(x => /^Tu pantalla 960x540/.test(x)), 12000); await bru.hasta("bru ve la pantalla de ana", v => v.videos.some(x => /^Pantalla de ana \d{3}/.test(x)), 12000); await bru.foto("11-video");
  await ana.foto("7-llamada"); await bru.di("llamada cam"); await ana.di("llamada pan"); await ana.hasta("al apagar desaparece", v => !v.videos.length); await bru.hasta("y en el otro también", v => !v.videos.length);
  await bru.di("llamada mudo"); await ana.hasta("silenciado en los dos lados", v => v.hablantes.includes("bru+-"));
  await espera(1500); await ana.di("llamada colgar"); await bru.hasta("al colgar uno se acaba", v => v.llamada === ""); await bru.hasta("queda la duración", v => /^ana: 📞 Llamada de \d+ s/.test(v.mensajes.at(-1)));
  await ana.di("llamada entrar"); await bru.hasta("segunda llamada", v => v.entrante === "ana", 8000); await bru.di("llamada rechazar"); await ana.hasta("rechazada", v => v.llamada === "" && v.aviso === "Ha rechazado la llamada");
  await ana.formulario("abrir:servidores", { nombre: "Los Pixeles" }, "servidor-crear");
  await ana.hasta("crea servidor", v => v.servidores.length === 1 && v.lista.includes("general") && v.titulo === "general");
  await ana.hasta("el bot está dentro", v => v.miembros.some(m => m.startsWith("RespawnIA")));
  await ana.formulario("abrir:invitar", { usos: "1" }, "invitar");
  const e = await ana.hasta("enlace de invitación", v => v.campos.some(c => c.includes("?invitacion="))); const enlace = e.campos.find(c => c.includes("?invitacion=")).split("|")[3];
  await bru.formulario("abrir:servidores", { enlace }, "unirse");
  await bru.hasta("entra con el enlace", v => v.titulo === "general" && v.servidores.length === 1);
  await ana.hasta("ana ve al nuevo", v => v.miembros.includes("bru*"));
  await ana.formulario("abrir:canal", { nombre: "avisos", tipo: "2" }, "canal-crear"); await ana.formulario("abrir:canal", { nombre: "sala", tipo: "1" }, "canal-crear");
  await ana.formulario("abrir:categoria", { nombre: "Zona" }, "categoria-crear");
  await bru.hasta("canales nuevos al momento", v => ["avisos", "sala", "ZONA"].every(x => v.lista.includes(x)));
  await ana.di("fila sala"); await bru.hasta("se ve quién está en el canal de voz", v => v.lista.includes("ana* — Hablando")); await bru.di("fila sala");
  await ana.hasta("voz en el servidor", v => v.hablantes.includes("bru+!"), 12000); await bru.di("llamada colgar"); await ana.hasta("ana sigue sola", v => v.llamada && v.hablantes.length === 1); await ana.di("llamada colgar");
  await bru.hasta("ya nadie habla", v => !v.lista.some(x => x.includes("Hablando")));
  await bru.di("fila avisos"); await bru.hasta("anuncios: no puede escribir", v => v.pista.includes("moderadores"));

  await ana.di("pulsar rol-nuevo"); let r = await ana.hasta("editor de rango", v => v.dialogoTitulo === "Rango");
  await ana.di("campo nombre=Jefes"); await ana.di("campo color=#ff8800"); await ana.di("campo rango=9"); await ana.di("campo p_messages=1"); await ana.foto("2-rango");
  await ana.di("pulsar " + r.campos.find(c => c.includes("rol-guardar")).split("|")[1]); await ana.hasta("guarda el rango", v => !v.dialogo);
  await ana.di("miembro bru"); r = await ana.hasta("ficha de miembro", v => v.campos.some(c => c.includes("|Jefes|")));
  await ana.di(`campo ${r.campos.find(c => c.includes("|Jefes|")).split("|")[1]}=1`); await ana.di("pulsar " + r.campos.find(c => c.includes("|rangos:")).split("|")[1]);
  await bru.hasta("con rango ya puede escribir", v => v.pista === "Mensaje para avisos"); await ana.hasta("grupo del rango", v => v.miembros.includes("Jefes — 1"));

  await bru.di("fila general"); await ana.di("fila general"); await bru.hasta("general", v => v.titulo === "general"); await ana.hasta("general", v => v.titulo === "general");
  await ana.di("enviar uno"); await bru.hasta("chat en el servidor", v => v.mensajes.includes("ana: uno"));
  await bru.di("mensaje responder uno"); await bru.di("enviar respuesta"); await ana.hasta("respuesta con cita", v => v.mensajes.includes("bru: respuesta <ana: uno>"));
  const id = (await sql("select id from public.messages where content='uno'"))[0].id;
  await bru.di(`pulsar reaccion:${id}:🔥`); await ana.hasta("reacción", v => v.mensajes.includes("ana: uno [🔥 1]"));
  await ana.di("mensaje menu uno"); await ana.hasta("menú del mensaje", v => v.dialogo && v.campos.some(c => c.startsWith("area|texto"))); await ana.di("campo texto=dos"); await ana.di("pulsar editar:" + id);
  await bru.hasta("edición", v => v.mensajes.some(m => m.startsWith("ana: dos (editado)")));
  await bru.di("escribe"); await ana.hasta("está escribiendo", v => v.escribiendo === "bru está escribiendo…"); await ana.hasta("deja de escribir", v => v.escribiendo === "", 5000);
  const icono = path.join(__dirname, "../app/ui/icono.png"), nota = path.join(SALIDA, "nota.txt"); fs.writeFileSync(nota, "hola");
  await ana.di("adjunto " + icono); await ana.hasta("foto elegida", v => v.adjuntos === "icono.png"); await ana.di("enviar mira esto");
  await bru.hasta("foto con miniatura", v => /^ana: mira esto\{icono\.png · \d+ KB\|(?!0x0)\d+x\d+\}$/.test(v.mensajes.at(-1)), 8000);
  await bru.di("adjunto " + nota); await bru.hasta("archivo elegido", v => v.adjuntos === "nota.txt"); await bru.di("enviar toma"); await ana.hasta("archivo", v => v.mensajes.at(-1) === "bru: toma{nota.txt · 4 B|0x0}");
  await ana.di("mensaje archivo toma"); await ana.hasta("descarga", v => v.aviso === "Guardado en Descargas: nota.txt"); ver("contenido intacto", fs.readFileSync(path.join(ana.datos, "Downloads/nota.txt"), "utf8") === "hola");
  await ana.di("grabar"); await ana.hasta("grabando", v => v.grabando); await espera(1200); await ana.di("grabar"); await ana.hasta("nota lista", v => !v.grabando && v.adjuntos === "nota-de-voz.ogg"); await ana.di("enviar ");
  await bru.hasta("llega la nota de voz", v => v.mensajes.at(-1).includes("▶ nota-de-voz.ogg")); const nota1 = (await sql("select id from public.messages where file_name='nota-de-voz.ogg'"))[0].id;
  await bru.hasta("la nota enseña su duración", v => /^0:0\d$/.test(v.duraciones[0])); await bru.foto("14-nota");
  await bru.di("oir nota-de-voz"); await bru.hasta("se reproduce", v => v.nota.startsWith("true|0.")); await bru.di("oir nota-de-voz"); await bru.hasta("se pausa", v => v.nota.startsWith("false|0.")); await bru.di("saltar 0.6"); await bru.hasta("salta a un punto", v => +v.nota.split("|")[1] >= 0.6); await bru.hasta("y termina", v => v.nota === "false|0.00|0:00", 6000);
  await ana.formulario("abrir:chat", { busca: "respue" }, "buscar-mensajes"); await ana.hasta("buscador", v => v.campos.some(c => c.includes("respuesta")) && !v.campos.some(c => c.includes("toma")));
  await ana.di("pulsar fijar:" + nota1); await espera(300); await ana.di("pulsar fijados"); await ana.hasta("fijados", v => v.dialogoTitulo === "Mensajes fijados" && v.campos.length === 1 && v.campos[0].includes("ana"));
  await ana.di("tema " + icono); await ana.hasta("imagen de fondo", v => v.conFondo); await ana.di("cerrar"); await espera(200); await ana.foto("8-fondo");
  await ana.di("pulsar abrir:tema"); await ana.hasta("personalizar", v => v.dialogoTitulo === "Personalizar"); await ana.foto("9-personalizar"); await ana.di("pulsar fondo-quitar"); await ana.hasta("quitar fondo", v => !v.conFondo);
  const elige = async t => { await ana.di("pulsar abrir:tema"); const v = await ana.hasta("tema " + t, v => v.temas?.length > 10); await ana.di("pulsar tema-poner:" + v.temas.indexOf(t) / 5); await espera(400); };
  await elige("Claro"); await ana.di("cerrar"); await ana.foto("10-claro"); await ana.di("tema " + icono); await espera(500); await ana.di("pulsar fondo-colores"); await ana.hasta("colores de la imagen", v => v.campos.some(c => c.startsWith("temas") && c.includes("Mi imagen"))); await ana.di("campo borroso=8"); await ana.di("campo compacto=1"); await ana.di("pulsar tema-guardar"); await espera(400); await ana.foto("15-personalizar"); await ana.di("cerrar"); await ana.foto("16-fondo"); await ana.di("pulsar tema-original"); await ana.hasta("volver al original", v => !v.conFondo); await ana.di("cerrar");
  await ana.di("retrato avatar " + icono); await ana.hasta("foto de perfil", v => /avatar-\d+\.\w+\|36$/.test(v.miCara), 6000); await ana.di("retrato portada " + icono); await espera(900); ver("portada guardada", /portada/.test((await sql("select banner_path p from public.profiles where username='ana'"))[0].p));
  await ana.di("campo marco=1"); await ana.foto("17-perfil"); await ana.di("pulsar yo-guardar"); await espera(400); ver("marco guardado", (await sql("select frame f from public.profiles where username='ana'"))[0].f === "neon");
  await ana.di("retrato servidor " + icono); await ana.hasta("icono del servidor", v => /servidor-/.test(v.iconoServidor)); await espera(500); await ana.di("cerrar"); await espera(300); await ana.foto("18-fotos");
  await ana.di("pulsar foto-quitar:avatar"); await ana.hasta("quitar la foto", v => v.miCara === "|0"); await ana.di("cerrar");
  await ana.foto("3-chat"); await ana.di("talla 400 760"); await espera(200); await ana.foto("4-movil"); await ana.di("talla 1180 760");
  await ana.hasta("se quita el aviso", v => !v.aviso, 9000);
  for (const p of ["General", "Canales", "Rangos", "Miembros", "Bot", "Bots", "Registro", "Baneados"]) { await ana.di("pulsar ajustes:" + p); await espera(250); const v = await ana.ver(); ver("ajustes: " + p, v.dialogo && v.dialogoTitulo.includes("Los Pixeles") && v.campos.length > 0 && (!v.aviso || v.aviso.startsWith("Guardado en")), v.aviso); if (["General", "Bot"].includes(p)) await ana.foto("5-" + p); }
  await ana.di("cerrar");

  await ana.formulario("abrir:yo", { mote: "Bru" }, "yo-guardar"); await ana.hasta("no deja usar el nombre de otro", v => /ya está en uso/.test(v.aviso)); ver("y no lo cambia", (await sql("select display_name d from public.profiles where username='ana'"))[0].d.toLowerCase() !== "bru"); await ana.di("cerrar"); await espera(200);
  await ana.formulario("ajustes:Bots", { usuario: "musi" }, "bot-crear"); await ana.hasta("crear un bot propio", v => v.dialogo && v.dialogoTitulo === "Bot @musi"); const idBot = (await sql("select id from public.bots"))[0].id;
  await ana.di("foto " + path.join(SALIDA, "12-bot.png")); await ana.di("campo ordenes=!hola = ¡Hola, {usuario}!"); await ana.di("campo nombre=Musi"); await ana.di("pulsar bot-cambiar:" + idBot); await espera(400); await ana.di("cerrar");
  await ana.di("fila general"); await ana.di("enviar !hola"); await ana.hasta("el bot contesta a su orden", v => v.mensajes.at(-1) === "Musi: ¡Hola, @ana!"); await ana.foto("13-bot"); await ana.di("pulsar bot-token:" + idBot); await ana.hasta("token", v => v.aviso.startsWith("Token copiado"));
  await ana.di("pulsar bot-borrar:" + idBot); await ana.hasta("borrar el bot", v => !v.mensajes.some(x => x.startsWith("Musi")));

  const b = (await sql("select id from public.profiles where username='bru'"))[0].id;
  await sql("delete from public.member_roles"); await ana.di("pulsar silenciar:10:" + b); await bru.hasta("silenciado", v => v.pista.startsWith("Estás silenciado"));
  await ana.di("pulsar silenciar:0:" + b); await bru.hasta("ya no", v => v.pista.startsWith("Mensaje para"));
  await sql("set session_replication_role=replica");
  await sql("insert into public.messages(channel_id,user_id,content) select (select channel_id from public.messages where content='dos'),$1,'relleno '||g from generate_series(1,120) g", [b]);
  await sql("set session_replication_role=origin");
  await ana.di("fila avisos"); await ana.di("fila general"); await ana.hasta("carga lo último", v => v.mensajes.length === 50 && v.mensajes[49] === "bru: relleno 120"); await ana.di("mas"); await ana.hasta("carga lo anterior", v => v.mensajes.length === 100);
  await ana.di("pulsar banear:" + b); await bru.hasta("baneado: pierde el servidor", v => v.servidores.length === 0);
  await ana.di("pulsar servidor-borrar"); await ana.hasta("borra el servidor", v => v.servidores.length === 0 && v.lista.some(x => x.startsWith("bru*")));

  const { execFileSync } = require("child_process");
  const mb = +execFileSync("powershell", ["-NoProfile", "-Command", `[int]((Get-Process -Id ${ana.p.pid}).PrivateMemorySize64/1MB)`]).toString();
  ver(`RAM ${mb} MB`, mb < 256);
  await ana.di("salir"); await espera(700); const a2 = new App("ana", 0); await a2.hasta("recuerda la sesión", v => v.pantalla === "app", 8000);
  ver("sesión cifrada en el disco", !fs.readFileSync(path.join(a2.datos, "sesion")).includes("access_token"));
  s.kill(); await a2.hasta("avisa sin conexión", v => v.sinConexion, 5000);
})().catch(e => { mal++; console.log("FALLO " + e.message); }).finally(() => { hijos.forEach(h => h.kill()); console.log(`TOTAL ${bien} ok, ${mal} mal`); process.exit(mal ? 1 : 0); });
