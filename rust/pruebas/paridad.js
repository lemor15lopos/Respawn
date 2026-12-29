const { App, ver, sql, espera, probar, SALIDA, fs, path } = require("./comun");

probar(async () => {
  const ana = new App("ana", 0), bru = new App("bru", 1);
  await ana.hasta("entrada", v => v.pantalla === "entrada", 8000);
  await ana.di("entrar ana@x.es clave123"); await bru.di("entrar bru@x.es clave123");
  await ana.hasta("ana entra", v => v.pantalla === "app"); await bru.hasta("bru entra", v => v.pantalla === "app");
  await ana.formulario("abrir:servidores", { nombre: "Los Pixeles" }, "servidor-crear"); await ana.hasta("servidor", v => v.titulo === "general");
  await ana.formulario("abrir:invitar", {}, "invitar"); const e = await ana.hasta("enlace", v => v.campos.some(c => c.includes("?invitacion="))), enlace = e.campos.find(c => c.includes("?invitacion=")).split("|")[3];
  await bru.di("externo " + enlace); let v = await bru.hasta("vista previa de la invitación", v => v.dialogoTitulo === "Te han invitado a Los Pixeles" && v.campos.some(c => c.includes("miembro"))); await bru.foto("invitacion");
  await bru.di("pulsar " + v.campos.find(c => c.includes("aceptar-invitacion")).split("|")[1]); await bru.hasta("entra", v => v.titulo === "general"); await ana.hasta("ana lo ve", v => v.miembros.some(m => m.startsWith("bru")));
  ver("corona del dueño", (await ana.ver()).extra.corona === "ana"); ver("principio del canal", (await ana.ver()).extra.principio);

  const sug = async (a, t) => { await a.di("borrador " + t); return JSON.parse(await a.di("sugiere " + t)); };
  await espera(600); let l = await sug(ana, "/"); ver("al escribir / salen los comandos", l.length === 8 && l.every(x => x.startsWith("/")), l);
  ver("filtra", (await sug(ana, "/encu")).join() === "/encuesta"); l = await sug(ana, "/encuesta "); ver("opciones", l.join().startsWith("pregunta,opciones"), l); ver("menciones", (await sug(ana, "hola @br")).join() === "bru"); l = await sug(ana, "eso :fueg"); ver("emojis", l[0]?.startsWith("🔥"), l); await ana.di("borrador ");
  await ana.di("texto /"); await espera(200); await ana.foto("ordenes"); await ana.di("borrador ");
  await ana.di("enviar /dado"); await ana.hasta("/dado", v => v.mensajes.at(-1)?.startsWith("RespawnIA:") && v.extra.botones?.startsWith("ana ha usado /dado"));
  await ana.di("enviar /encuesta pregunta: ¿Cena? opciones: Pizza | Tortilla"); await bru.hasta("encuesta con botones", v => /Pizza/.test(v.extra.botones)); await bru.foto("encuesta");
  const o = (await bru.ver()).extra.botones?.split("|")[1].split(",").find(x => x.includes("Tortilla")); await bru.di("boton 📊|" + o); await ana.hasta("bru vota y se cuenta", v => /1/.test(v.mensajes.at(-1)) && /Tortilla/.test(v.mensajes.at(-1)));
  await ana.di("enviar /ayuda"); await ana.hasta("respuesta privada", v => v.extra.susurro); ver("solo para quien lo usa", !(await bru.ver()).extra.susurro); await ana.foto("susurro");
  await ana.di("enviar /encuesta"); await ana.hasta("si falta algo lo dice y no se pierde", v => v.aviso.includes("Falta") && v.borrador === "/encuesta"); await ana.di("borrador ");
  await ana.di("enviar /nada de nada"); await ana.hasta("lo que no es comando se envía", v => v.mensajes.at(-1) === "ana: /nada de nada");
  await ana.di("enviar hola @BRU ven"); await bru.hasta("mención por nombre", v => v.mensajes.at(-1) === "ana: hola @BRU ven");
  await ana.formulario("abrir-perfil:yo", { mote: "Anita" }, "yo-guardar"); await bru.hasta("ve el nombre nuevo sin reabrir", v => v.mensajes.at(-1) === "Anita: hola @BRU ven");
  await ana.formulario("abrir-perfil:yo", { mote: "ana" }, "yo-guardar"); await bru.hasta("y otra vez el de antes", v => v.mensajes.at(-1) === "ana: hola @BRU ven");

  await ana.hasta("el bot tiene su cara", v => v.extra.carasBot > 0);
  await ana.di("miembro RespawnIA"); await ana.hasta("ficha del bot", v => v.campos.some(c => c.includes("RespawnIA"))); await espera(500); await ana.foto("ficha-bot"); await ana.di("cerrar");
  ver("sugiere @todos", (await sug(bru, "@to")).join() === "Avisar a todo el canal", await sug(bru, "@to")); await bru.di("borrador ");
  await ana.di("enviar venga @todos"); await bru.hasta("@todos resalta a los demás", v => v.mensajes.at(-1) === "ana: venga @todos" && v.extra.nombrado); await bru.foto("todos"); ver("a quien lo escribe no", !(await ana.ver()).extra.nombrado);

  await ana.di("borrador a medias"); await ana.di("adjunto " + path.join(__dirname, "../app/ui/icono.png")); await ana.hasta("miniatura del adjunto", v => v.extra.adjuntos.length === 1 && +v.extra.adjuntos[0].split("|")[1] > 0);
  const n = path.join(SALIDA, "nota.txt"); fs.writeFileSync(n, "x"); await ana.di("adjunto " + n); await ana.hasta("se añaden, no se cambian", v => v.extra.adjuntos.length === 2); await ana.foto("adjuntos");
  if (!process.env.SINVOZ) { await ana.di("pulsar captura"); await ana.hasta("captura de pantalla", v => v.extra.adjuntos.length === 3 && v.extra.adjuntos[2].startsWith("captura")); await ana.di("quitar 2"); } await ana.di("quitar 0"); await ana.hasta("quitar uno", v => v.adjuntos === "nota.txt");
  await ana.formulario("abrir:canal", { nombre: "otro" }, "canal-crear"); await ana.hasta("canal nuevo", v => v.lista.includes("otro")); await ana.di("fila otro"); await ana.hasta("borrador aparte", v => v.titulo === "otro" && v.borrador === "" && !v.adjuntos);
  await ana.di("fila general"); await ana.hasta("y vuelve", v => v.titulo === "general" && v.borrador === "a medias" && v.adjuntos === "nota.txt"); await ana.di("quitar 0"); await ana.di("borrador ");
  await ana.di("pulsar editar-ultimo"); v = await ana.hasta("editar el último", v => v.extra.editando !== ""); await ana.foto("editar"); await ana.di(`corregir ${v.extra.editando} cambiado`); await bru.hasta("editado", v => v.mensajes.at(-1)?.startsWith("ana: cambiado")); ver("se cierra al guardar", (await ana.ver()).extra.editando === "");
  await ana.di("adjunto " + path.join(__dirname, "../app/ui/icono.png")); await ana.di("enviar foto"); await bru.hasta("foto", v => /foto\{icono/.test(v.mensajes.at(-1)) && !/0x0/.test(v.mensajes.at(-1)), 8000); await bru.di("mensaje ampliar foto"); await bru.hasta("ampliar la foto", v => /^foto:\d+\|\d{2,}/.test(v.extra.grande)); await bru.foto("visor"); await bru.di("cerrar-grande");

  const g = (await sql("select id from public.channels where name='general'"))[0].id, b = (await sql("select id from public.profiles where username='bru'"))[0].id;
  await sql("set session_replication_role=replica"); await sql("insert into public.messages(channel_id,user_id,content,created_at) select $1,$2,'relleno '||g,now()-interval '1 hour'+g*interval '1 second' from generate_series(1,120) g", [g, b]); await sql("set session_replication_role=origin");
  await ana.di("fila otro"); await ana.hasta("otro", v => v.titulo === "otro"); await ana.di("fila general"); await ana.hasta("lo último", v => v.mensajes.at(-1) === "bru: relleno 120"); ver("sin principio si hay más", !(await ana.ver()).extra.principio);
  const id = (await sql("select id from public.messages where content like '/nada%'"))[0].id; await ana.di("pulsar saltar:" + id); await ana.hasta("salta a un mensaje antiguo", v => v.extra.destacado === String(id)); await ana.foto("salto");
  await ana.di("fila otro"); await espera(200); await bru.di("enviar nuevo uno"); await ana.hasta("sin leer", v => v.lista.some(x => x === "general•")); await ana.di("fila general"); await ana.hasta("separador de nuevos", v => v.extra.corte === "nuevo uno"); await ana.foto("nuevos");

  await ana.formulario("abrir:categoria", { nombre: "Uno" }, "categoria-crear"); await ana.formulario("abrir:categoria", { nombre: "Dos" }, "categoria-crear"); await ana.hasta("categorías", v => v.lista.indexOf("Uno") < v.lista.indexOf("Dos") && v.lista.includes("Dos"));
  const [k2] = await sql("select id from public.categories where name='Dos'"); await ana.di("pulsar categoria-subir:" + k2.id); await ana.hasta("reordenar", v => v.lista.includes("Dos") && v.lista.indexOf("Dos") < v.lista.indexOf("Uno")); await ana.di("cerrar");
  await sql("update public.channels set category_id=$1 where name='otro'", [k2.id]); await ana.hasta("en su categoría", v => v.lista.indexOf("otro") === v.lista.indexOf("Dos") + 1); await ana.di("fila Dos"); await ana.hasta("plegar", v => !v.lista.includes("otro")); await ana.di("fila Dos"); await ana.hasta("desplegar", v => v.lista.includes("otro"));
  await bru.formulario("abrir:amigo", { usuario: "ana" }, "buscar"); await ana.di("servidor "); await ana.hasta("solicitud", v => v.lista.some(x => x.includes("Quiere ser"))); await ana.foto("solicitud");

  await ana.di("servidor Los Pixeles"); await ana.hasta("vuelve", v => v.titulo === "general"); await ana.di("llamada entrar"); await ana.hasta("se puede llamar en un canal de texto", v => v.llamada === "Esperando a alguien" && v.extra.aqui);
    await ana.di("pulsar abrir:voz"); await espera(500); await ana.foto("aislamiento"); await ana.formulario("abrir:voz", { limpieza: "1" }, "voz-guardar"); await espera(400); const lim = (await ana.guardado())?.limpieza; process.env.SINVOZ || ver("aislamiento de voz guardado", lim === "voz", lim);
  await ana.di("enviar /tts accion: entrar"); await espera(900); await bru.di("enviar léeme esto https://x.com"); await espera(700); const d = await ana.dicho(); process.env.SINVOZ || ver("lee en voz alta", d === "bru dice: léeme esto un enlace", d); ver("solo en la llamada", !await bru.dicho()); await ana.di("llamada colgar");
});
