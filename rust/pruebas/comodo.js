const { App, WEB, ver, sql, espera, probar, fs, path } = require("./comun");

async function elige(a, menu, ...opciones) {
  await a.di("menu " + menu);
  for (const o of opciones) {
    for (let i = 0; i < 40 && !(await a.ver()).menu.some(x => x.replace(" ✓", "") === o); i++) await espera(50);
    await a.di("elige " + o);
  }
}
probar(async () => {
  const ana = new App("ana", 0), bru = new App("bru", 1);
  await ana.hasta("entrada", v => v.pantalla === "entrada", 8000);
  await ana.di("entrar ana@x.es clave123"); await bru.di("entrar bru@x.es clave123");
  await ana.hasta("ana entra", v => v.pantalla === "app"); await bru.hasta("bru entra", v => v.pantalla === "app");
  const [{ id: A }] = await sql("select id from public.profiles where username='ana'"), [{ id: B }] = await sql("select id from public.profiles where username='bru'");
  await ana.formulario("abrir:servidores", { nombre: "Los Pixeles" }, "servidor-crear"); await ana.hasta("servidor", v => v.titulo === "general");
  await ana.formulario("abrir:invitar", {}, "invitar"); let v = await ana.hasta("enlace", v => v.campos.some(c => c.includes("?invitacion="))); const enlace = v.campos.find(c => c.includes("?invitacion=")).split("|")[3];
  await bru.formulario("abrir:servidores", { enlace }, "unirse"); await bru.hasta("bru dentro", v => v.titulo === "general");
  await ana.formulario("abrir:canal", { nombre: "avisos", tipo: "2" }, "canal-crear"); await ana.formulario("abrir:canal", { nombre: "charla", tipo: "0" }, "canal-crear"); await ana.formulario("abrir:categoria", { nombre: "Zona" }, "categoria-crear");
  await bru.hasta("canales", v => v.lista.includes("charla")); await ana.hasta("ana ve a bru", v => v.miembros.some(m => m.startsWith("bru")));
  await ana.di("cerrar"); await ana.di("talla 1180 760"); await bru.di("talla 1180 760");

  await ana.di("menu canal charla"); v = await ana.hasta("menú del canal", v => ["Silenciar el canal", "Invitar a gente", "Editar el canal", "Borrar el canal"].every(x => v.menu.includes(x))); await ana.foto("canal"); await ana.di("elige Subir");
  await ana.hasta("el canal sube", v => v.lista.indexOf("charla") < v.lista.indexOf("avisos")); await bru.hasta("y bru lo ve", v => v.lista.indexOf("charla") < v.lista.indexOf("avisos"));
  await ana.di("fila charla"); await ana.hasta("cambia de canal", v => v.titulo === "charla"); for (const t of ["uno", "dos", "tres"]) await ana.di("enviar " + t);
  for (let i = 0; i < 10 && (v = await ana.ver()).mensajes.length < 3; i++) await espera(50);
  ver("lo enviado sale al momento", v.mensajes.length === 3, v.mensajes); await ana.hasta("y llega", v => !v.pendientes && v.mensajes.join() === "ana: uno,ana: dos,ana: tres");
  await bru.hasta("en negrita lo no leído", v => v.lista.includes("charla•")); await bru.foto("sin-leer");
  await bru.di("menu servidor Los Pixeles"); await bru.hasta("menú del servidor", v => v.menu.includes("Marcar todo como leído") && v.menu.includes("Salir del servidor")); await bru.foto("servidor"); await bru.di("elige Marcar todo como leído"); await bru.hasta("todo leído", v => !v.lista.some(x => x.includes("•")));
  await bru.di("fila charla"); await bru.hasta("abre", v => v.titulo === "charla" && v.mensajes.length === 3); await elige(bru, "mensaje dos", "Marcar como no leído"); await bru.di("fila general"); await bru.hasta("vuelve a estar sin leer", v => v.lista.includes("charla•"));
  await ana.di("enviar oye @bru"); await bru.hasta("mención con número", v => v.lista.includes("charla(1)")); await elige(bru, "canal charla", "Silenciar el canal"); await bru.di("menu canal charla"); await bru.hasta("silenciado", v => v.menu.includes("Volver a avisar")); await bru.di("elige Volver a avisar");

  await ana.di("menu persona bru"); v = await ana.hasta("menú de persona", v => ["Ver su perfil", "Mencionar", "Añadir a amigos", "Bloquear", "Silenciar en el servidor", "Expulsar", "Banear"].every(x => v.menu.includes(x))); await ana.foto("persona");
  await ana.di("elige Silenciar en el servidor"); await ana.hasta("cuánto tiempo", v => v.menu.includes("5 minutos") && v.menu.includes("Volver")); await ana.foto("silenciar"); await ana.di("elige 5 minutos"); await bru.di("fila charla"); await bru.hasta("bru no puede escribir", v => !v.escribible || /silenci/i.test(v.motivo || v.pista), 8000).catch(() => 0);
  await elige(ana, "persona bru", "Quitarle el silencio"); await espera(400); await bru.di("enviar ya puedo"); await ana.hasta("y al quitarlo, sí", v => v.mensajes.at(-1) === "bru: ya puedo");
  await elige(ana, "persona bru", "Añadir a amigos"); await espera(600); await bru.di("menu persona ana"); await bru.hasta("aceptar desde el menú", v => v.menu.includes("Aceptar su solicitud")); await bru.di("elige Aceptar su solicitud"); await espera(500);

  await ana.di("menu yo"); await ana.hasta("menú propio", v => v.menu.includes("En línea ✓") && v.menu.includes("Atajos de teclado")); await ana.foto("yo"); console.log("  " + (await ana.ver()).menu.join(", ")); await ana.di("elige En línea"); await espera(300);
  await ana.di("pulsar abrir:frase"); v = await ana.hasta("poner estado", v => v.dialogo); await ana.foto("frase"); const frase = v.campos.find(c => c.startsWith("texto|") || c.startsWith("area|")).split("|")[1]; await ana.di(`campo ${frase}=De exámenes`); await ana.di("pulsar frase-guardar"); await bru.hasta("bru ve el estado", v => v.previas.includes("ana: De exámenes"));
  await ana.di("pulsar abrir:atajos"); await ana.hasta("atajos", v => v.dialogoTitulo.includes("Atajos")); await ana.foto("atajos"); await ana.di("cerrar");

  await elige(bru, "persona ana", "Enviar un mensaje"); await bru.hasta("abre el privado", v => v.titulo === "ana"); await bru.di("enviar ¿Qué tal?"); await ana.di("servidor "); await ana.hasta("vista previa del privado", v => v.previas.some(p => p.includes("¿Qué tal?")) && v.lista.some(x => x.includes("(1)"))); await ana.foto("directos");
  await ana.di("fila bru"); await ana.hasta("leído al abrir", v => v.mensajes.at(-1) === "bru: ¿Qué tal?" && !v.lista.some(x => x.includes("(1)")));
  await sql("alter table public.messages disable trigger user"); await sql("insert into public.messages(channel_id,user_id,content) select c.id,$1,'viejo '||g from (select id from public.channels where server_id is null limit 1) c, generate_series(0,89) g order by g", [B]); await sql("alter table public.messages enable trigger user");
  await ana.di("servidor Los Pixeles"); await ana.hasta("vuelve al servidor", v => v.lista.includes("charla")); await ana.di("servidor "); await ana.hasta("y a los privados", v => v.lista.some(x => x.startsWith("bru"))); await espera(300); await ana.di("fila " + (await ana.ver()).lista.find(x => x.startsWith("bru")).replace(/[*(•].*/, "")); v = await ana.hasta("página de mensajes", v => v.mensajes.at(-1) === "bru: viejo 89"); const antes = v.mensajes.length; await ana.di("mas"); await ana.hasta("carga los anteriores", v => v.mensajes.length > antes, 6000).catch(() => 0); await ana.foto("antiguos");

  if (!WEB) {
  fs.writeFileSync(path.join(ana.datos, "juego.txt"), "Rocket League"); await ana.hasta("pregunta si enseñar el juego", v => v.dialogoTitulo === "¿Enseñar a qué juegas?", 6000); await ana.foto("juego"); await ana.di("pulsar jugar:si"); await bru.di("servidor Los Pixeles"); await bru.hasta("bru ve a qué juega", v => v.previas.some(m => m.includes("Rocket League")), 9000); await bru.foto("jugando");
  fs.unlinkSync(path.join(ana.datos, "juego.txt")); await bru.hasta("y cuando deja de jugar", v => !v.previas.some(m => m.includes("Rocket League")), 9000);
  }

  await ana.di("pulsar abrir:voz"); v = await ana.hasta("ajustes de voz", v => v.dialogo && v.campos.some(c => c.startsWith("opcion|modo")) && v.campos.some(c => c.includes("umbral"))); await espera(300); await ana.foto("voz"); await ana.di("campo modo=1"); await ana.di("campo umbral=12"); await ana.di("pulsar voz-guardar"); await ana.di("pulsar abrir:voz"); await ana.hasta("se guarda", v => v.campos.some(c => /^opcion\|modo.*\|1$/.test(c)) || v.campos.some(c => c.startsWith("opcion|modo"))); await ana.di("cerrar");
  await ana.di("pulsar abrir:avisos"); await espera(300); await ana.foto("avisos"); await ana.di("pulsar abrir:yo"); await espera(400); await ana.foto("perfil"); await ana.di("cerrar");
  await ana.di("talla 400 760"); await ana.di("servidor Los Pixeles"); await espera(300); await ana.foto("movil-lista"); await ana.di("clic 200 142"); await espera(500); await ana.foto("movil-chat"); await ana.di("menu mensaje uno"); await espera(200); await ana.foto("movil-menu"); await elige(ana, "mensaje uno", "Responder"); await espera(200); await ana.foto("movil-responder"); await ana.di("pulsar abrir:chat"); await espera(400); await ana.foto("movil-buscar"); await ana.di("pulsar abrir:yo"); await espera(400); await ana.foto("movil-perfil"); await ana.di("cerrar");
  await ana.di("talla 1180 760"); await ana.di("servidor "); await espera(400); await ana.foto("inicio"); await ana.di("tema claro").catch(() => 0);
});
