const { App, WEB, ver, sql, espera, probar, SALIDA, fs, path } = require("./comun");

probar(async s => {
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
  await ana.di("clic 700 698"); await ana.di("texto ¡Hola, ñandú!"); await ana.di("intro");
  await ana.hasta("escribe con el teclado y envía", v => v.mensajes.join() === "ana: ¡Hola, ñandú!" && v.borrador === "");
  await bru.hasta("bru lo recibe sin leer", v => v.lista.some(x => x === "ana*(1)"));
  await espera(300); ver("aviso con la ventana en segundo plano", await bru.aviso() === "ana\n¡Hola, ñandú!", await bru.aviso());

  if (!process.env.SINVOZ) {
  await ana.di("fila bru"); await ana.hasta("se puede llamar", v => v.puedeLlamar); await ana.di("llamada entrar");
  await bru.hasta("suena la llamada", v => v.entrante === "ana", 8000); await espera(200); ver("aviso de llamada", await bru.aviso() === "ana\n📞 Te está llamando"); await bru.foto("6-entrante"); await bru.di("llamada contestar");
  await ana.hasta("ana oye a bru", v => v.llamada === "En llamada" && v.hablantes.includes("bru+!"), 12000); await bru.hasta("bru oye a ana", v => v.hablantes.includes("ana+!"), 12000);
  await bru.di("llamada cam"); await ana.hasta("ana ve la cámara de bru", v => v.videos.length === 1 && /^bru \d{3}/.test(v.videos[0]), 12000); await bru.hasta("bru se ve a sí mismo", v => v.videos.some(x => /^Tú \d{3}/.test(x)));
  await ana.di("llamada pan"); await ana.hasta("ana ve lo que transmite", v => v.videos.some(x => (m => m && +m[1] >= 300 && Math.abs(m[1] / m[2] - 16 / 9) < 0.05)(/^Tu pantalla (\d+)x(\d+)/.exec(x))), 12000); await bru.hasta("bru ve la pantalla de ana", v => v.videos.some(x => /^Pantalla de ana \d{3}/.test(x)), 12000); await bru.foto("11-video");
  await ana.foto("7-llamada"); await bru.di("llamada cam"); await ana.di("llamada pan"); await ana.hasta("al apagar desaparece", v => !v.videos.length); await bru.hasta("y en el otro también", v => !v.videos.length);
  await bru.di("llamada mudo"); await ana.hasta("silenciado en los dos lados", v => v.hablantes.includes("bru+-"));
  await espera(1500); await ana.di("llamada colgar"); await bru.hasta("al colgar uno, el otro se queda", v => v.llamada === "Esperando a alguien"); await bru.di("llamada colgar"); await bru.hasta("queda la duración", v => /^ana: 📞 Llamada de \d+ s/.test(v.mensajes.at(-1)));
  await ana.di("llamada entrar"); await bru.hasta("segunda llamada", v => v.entrante === "ana", 8000); await bru.di("llamada rechazar"); await ana.hasta("rechazada", v => v.llamada === "Esperando a alguien" && v.aviso === "Ha rechazado la llamada"); await ana.di("llamada colgar");
  }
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
  await bru.hasta("canales nuevos al momento", v => ["avisos", "sala", "Zona"].every(x => v.lista.includes(x)));
  if (!process.env.SINVOZ) {
  await ana.di("fila sala"); await bru.hasta("se ve quién está en el canal de voz", v => v.lista.includes("ana* — Hablando")); await bru.di("llamada mudo"); await bru.di("fila sala");
  await ana.hasta("voz en el servidor", v => v.hablantes.includes("bru+!"), 12000); await bru.di("llamada colgar"); await ana.hasta("ana sigue sola", v => v.llamada && v.hablantes.length === 1); await ana.di("llamada colgar");
  await bru.hasta("ya nadie habla", v => !v.lista.some(x => x.includes("Hablando")));
  }
  await bru.di("fila avisos"); await bru.hasta("anuncios: no puede escribir", v => v.pista.includes("moderadores"));

  await ana.di("pulsar rol-nuevo"); let r = await ana.hasta("editor de rango", v => v.dialogoTitulo === "Rango");
  await ana.di("campo nombre=Jefes"); await ana.di("campo color=#ff8800"); await ana.di("campo rango=9"); await ana.di("campo p_messages=1"); await ana.foto("2-rango");
  await ana.di("pulsar " + r.campos.find(c => c.includes("rol-guardar")).split("|")[1]); await ana.hasta("guarda el rango", v => v.dialogoTitulo !== "Rango"); await ana.di("cerrar"); await ana.hasta("se cierra", v => !v.dialogo);
  for (let i = 0; i < 6; i++) { await ana.di("miembro bru"); await ana.hasta("se abre " + i, v => v.dialogo); await ana.di("cerrar"); }
  await ana.di("miembro bru"); await espera(400); ver("cerrar y abrir seguido no la cierra", (await ana.ver()).dialogo); r = await ana.hasta("ficha de miembro", v => v.dialogo && v.campos.some(c => c.includes("|Jefes|")));
  await ana.di(`campo ${r.campos.find(c => c.includes("|Jefes|")).split("|")[1]}=1`); await ana.di("pulsar " + r.campos.find(c => c.includes("|rangos:")).split("|")[1]);
  await bru.hasta("con rango ya puede escribir", v => v.pista === "Mensaje para avisos"); await ana.hasta("grupo del rango", v => v.miembros.includes("Jefes — 1"));

  await bru.di("fila general"); await ana.di("fila general"); await bru.hasta("general", v => v.titulo === "general"); await ana.hasta("general", v => v.titulo === "general");
  await bru.di("enviar mira https://ejemplo.es/a."); await ana.hasta("vista previa del enlace", v => /^https:\/\/ejemplo\.es\/a\|Ejemplo\|Un título de prueba\|\d+$/.test(v.extra.vistas.join()), 8000); await ana.foto("20-vista"); await bru.di("enviar y https://nada.es"); await ana.hasta("sin vista si no hay datos", v => v.mensajes.at(-1).includes("nada.es") && v.extra.vistas.length === 1);
  await ana.di("enviar uno"); await bru.hasta("chat en el servidor", v => v.mensajes.includes("ana: uno"));
  await bru.di("mensaje responder uno"); await bru.di("enviar respuesta"); await ana.hasta("respuesta con cita", v => v.mensajes.includes("bru: respuesta <ana: uno>"));
  const id = (await sql("select id from public.messages where content='uno'"))[0].id;
  await bru.di(`pulsar reaccion:${id}:🔥`); await ana.hasta("reacción", v => v.mensajes.includes("ana: uno [🔥 1]"));
  await ana.di("menu mensaje uno"); await ana.hasta("menú del mensaje", v => ["Responder", "Editar", "Fijar en el canal", "Borrar el mensaje"].every(x => v.menu.includes(x))); await ana.foto("21-menu"); await ana.di("elige Editar"); await ana.hasta("editar desde el menú", v => v.extra.editando === String(id) && !v.menu.length); await ana.di(`corregir ${id} dos`);
  await bru.hasta("edición", v => v.mensajes.some(m => m.startsWith("ana: dos (editado)")));
  await bru.di("escribe"); await ana.hasta("está escribiendo", v => v.escribiendo === "bru está escribiendo…"); await ana.hasta("deja de escribir", v => v.escribiendo === "", 5000);
  const icono = path.join(__dirname, "../app/ui/icono.png"), nota = path.join(SALIDA, "nota.txt"); fs.writeFileSync(nota, "hola");
  await ana.di("adjunto " + icono); await ana.hasta("foto elegida", v => v.adjuntos === "icono.png"); await ana.di("enviar mira esto");
  await bru.hasta("foto con miniatura", v => /^ana: mira esto\{icono\.png · \d+ KB\|(?!0x0)\d+x\d+\}$/.test(v.mensajes.at(-1)), 8000);
  await bru.di("adjunto " + nota); await bru.hasta("archivo elegido", v => v.adjuntos === "nota.txt"); await bru.di("enviar toma"); await ana.hasta("archivo", v => v.mensajes.at(-1) === "bru: toma{nota.txt · 4 B|0x0}");
  await ana.di("mensaje archivo toma"); await ana.hasta("descarga", v => v.aviso === "Guardado en Descargas: nota.txt"); let bajada = ""; for (let i = 0; i < 50 && !bajada; i++) { try { bajada = fs.readFileSync(path.join(ana.datos, "Downloads/nota.txt"), "utf8"); } catch {} bajada || await espera(100); } ver("contenido intacto", bajada === "hola");
  let nota1 = null;
  if (!process.env.SINVOZ) {
  await ana.di("grabar"); await ana.hasta("grabando", v => v.grabando); await espera(1200); await ana.di("grabar"); await ana.hasta("nota lista", v => !v.grabando && v.adjuntos === "nota-de-voz.ogg"); await ana.di("enviar ");
  await bru.hasta("llega la nota de voz", v => v.mensajes.at(-1).includes("▶ nota-de-voz.ogg")); nota1 = (await sql("select id from public.messages where file_name='nota-de-voz.ogg'"))[0].id;
  await bru.hasta("la nota enseña su duración", v => /^0:0\d$/.test(v.duraciones[0])); await bru.foto("14-nota");
  await bru.di("oir nota-de-voz"); await bru.hasta("se reproduce", v => v.nota.startsWith("true|0.")); await bru.di("oir nota-de-voz"); await bru.hasta("se pausa", v => v.nota.startsWith("false|0.")); await bru.di("saltar 0.6"); await bru.hasta("salta a un punto", v => +v.nota.split("|")[1] >= 0.6); await bru.hasta("y termina", v => v.nota === "false|0.00|0:00", 6000);
  }
  await ana.di("pulsar abrir:chat"); await ana.hasta("panel de búsqueda", v => v.panel === "buscar"); await ana.di("hallar respue"); await ana.hasta("buscador", v => v.hallados.length === 1 && v.hallados[0].startsWith("bru: respuesta|")); await ana.foto("22-buscar");
  await ana.di("hallar de:ana tiene:foto"); await ana.hasta("filtros al buscar", v => v.hallados.length === 1 && v.hallados[0].startsWith("ana: mira esto")); await ana.di("hallar todo respue"); await ana.hasta("en todo el servidor", v => v.hallados.length === 1);
  nota1 ||= (await sql("select id from public.messages where user_id=(select id from public.profiles where username='ana') order by id desc limit 1"))[0].id; await ana.di("pulsar fijar:" + nota1); await espera(300); await ana.di("pulsar fijados"); await ana.hasta("fijados", v => v.panel === "fijados" && v.hallados.length === 1 && v.hallados[0].startsWith("ana"));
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

  const mb = await ana.ram();
  ver(`RAM ${mb} MB`, mb < 256);
  await ana.di("salir"); await espera(700); const a2 = new App("ana", 0); await a2.hasta("recuerda la sesión", v => v.pantalla === "app", 8000);
  WEB || ver("sesión cifrada en el disco", !fs.readFileSync(path.join(a2.datos, "sesion")).includes("access_token"));
  s.kill(); await a2.hasta("avisa sin conexión", v => v.sinConexion, 5000);
});
