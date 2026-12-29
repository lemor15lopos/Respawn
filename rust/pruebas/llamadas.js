const { App, ver, sql, espera, probar, SALIDA, fs, path } = require("./comun");

probar(async () => {
  const icono = path.join(__dirname, "../app/ui/icono.png");
  const ana = new App("ana", 0), bru = new App("bru", 1);
  await ana.hasta("entrada", v => v.pantalla === "entrada", 8000);
  await ana.di("entrar ana@x.es clave123"); await bru.di("entrar bru@x.es clave123");
  await ana.hasta("ana entra", v => v.pantalla === "app"); await bru.hasta("bru entra", v => v.pantalla === "app");
  await ana.formulario("abrir:amigo", { usuario: "bru" }, "buscar"); await bru.hasta("solicitud", v => v.lista.some(x => x.startsWith("ana")));
  await bru.di("pulsar aceptar:" + (await sql("select id from public.friendships"))[0].id); await ana.hasta("amigos", v => v.lista.includes("bru*"));
  await ana.formulario("abrir:servidores", { nombre: "Los Pixeles" }, "servidor-crear"); await ana.hasta("servidor", v => v.titulo === "general");

  await ana.di("pulsar abrir:ir"); await ana.hasta("Ctrl+K", v => v.dialogoTitulo === "Ir a un chat"); let l = JSON.parse(await ana.di("sitios ")); ver("canales y amigos", l.some(x => x.startsWith("general|ir:")) && l.some(x => x.startsWith("bru|")), l);
  l = JSON.parse(await ana.di("sitios bru")); ver("filtra", l.length === 1); await espera(200); await ana.foto("saltador"); await ana.di("pulsar " + l[0].split("|")[1]); await ana.hasta("abre el chat", v => v.titulo === "bru" && !v.dialogo);

  await ana.di("llamada entrar"); await bru.hasta("suena", v => v.entrante === "ana", 8000); await bru.di("llamada contestar"); await ana.hasta("en llamada", v => v.llamada === "En llamada" && v.hablantes.includes("bru+!"), 12000);
  await ana.hasta("cuenta el tiempo", v => /^0:0[1-9]$/.test(v.extra.tiempo)); ver("volumen por persona", (await ana.ver()).extra.volumen.join() === "-1,100");
  const b = (await sql("select id from public.profiles where username='bru'"))[0].id; await ana.di(`llamada volumen:${b}:40`); const g = path.join(ana.datos, (await sql("select id from public.profiles where username='ana'"))[0].id + ".json"); await espera(200); ver("se guarda el volumen", JSON.parse(fs.readFileSync(g)).volumenes[b] === 40);
  await ana.di("pulsar abrir:compartir"); await ana.hasta("elegir calidad", v => v.dialogoTitulo === "Compartir pantalla"); await ana.hasta("pantallas y ventanas para elegir", v => v.extra.fuentes.length === 4 && v.campos.some(c => c.startsWith("fuentes|")) && v.campos.some(c => c.startsWith("casilla|sonido"))); await ana.foto("calidad"); await ana.di("campo fuente=p:1"); await ana.di("campo calidad=1"); await ana.di("campo prioridad=1"); await ana.di("pulsar compartir");
  await bru.hasta("bru ve la pantalla", v => v.videos.some(x => /^Pantalla de ana \d{3}/.test(x)), 12000); const c = JSON.parse(fs.readFileSync(g)); ver("recuerda la calidad", c.calidad === "1080p60" && c.nitidez === true); await bru.foto("pantalla");
  let q = await ana.hasta("me veo mi pantalla", v => v.videos.some(x => /^Pantalla de|^Tu pantalla/.test(x))); console.log("  propia: " + q.videos + " | bru ve: " + (await bru.ver()).videos); await ana.di("teatro 1"); await espera(700); console.log("  ampliada: " + (await ana.ver()).videos + " ritmo " + JSON.stringify((await ana.ver()).extra.ritmo)); await ana.foto("propia"); await ana.di("teatro 0");
  await bru.di("grande Pantalla de ana"); await bru.hasta("en grande, con su sonido y sin pantalla completa", v => /^pan-/.test(v.extra.grande) && !v.extra.completa && v.extra.sonidoPantalla === 100); await bru.di("clic 500 300"); await espera(700); ver("un clic no la cierra", /^pan-/.test((await bru.ver()).extra.grande));
  await bru.di("texto f"); await bru.hasta("F: pantalla completa", v => v.extra.completa); await bru.di("medir"); await espera(3000); console.log("  completa: " + await bru.di("medir")); await bru.foto("completa"); await bru.di("esc"); await bru.hasta("Esc sale de pantalla completa y sigue en grande", v => !v.extra.completa && /^pan-/.test(v.extra.grande)); await bru.di("clic 500 300"); await bru.di("clic 500 300"); await bru.hasta("doble clic: pantalla completa", v => v.extra.completa);
  await ana.di("pulsar abrir:compartir"); await ana.hasta("cambiar de fuente", v => v.extra.fuentes.length === 4); await ana.di("campo fuente=p:2"); await ana.di("campo sonido=0"); await ana.di("pulsar compartir"); await bru.hasta("cambia sin cortar y sin sonido", v => v.extra.completa && v.extra.sonidoPantalla === -1, 9000);
  await ana.di("llamada pan"); await bru.hasta("al dejar de compartir se sale solo", v => !v.extra.completa && v.extra.grande.startsWith("|") && !v.videos.length, 8000); await ana.di("pulsar abrir:compartir"); await ana.di("pulsar compartir"); await bru.hasta("vuelve a compartir", v => v.videos.some(x => /^Pantalla de ana \d{3}/.test(x)), 12000);
  await bru.di("llamada sordo"); await ana.hasta("sordo", v => v.hablantes.some(h => h.startsWith("bru+") && h.includes("-"))); await espera(300); await ana.foto("sordo"); await bru.di("teatro 1"); await espera(200); await bru.foto("teatro"); await bru.di("teatro 0");
  await ana.di("servidor Los Pixeles"); await ana.hasta("la barra sigue desde otro chat", v => v.titulo === "general" && v.llamada === "En llamada" && !v.extra.aqui); await espera(200); await ana.foto("barra"); await ana.di("llamada pan"); await ana.di("llamada colgar"); await bru.hasta("se queda esperando", v => v.llamada === "Esperando a alguien"); await bru.di("llamada colgar");

  await ana.di("encuadrar " + icono); await ana.hasta("encuadrar la foto", v => v.dialogoTitulo === "Encuadra la imagen"); await ana.di("suelto rx=0.6"); await ana.di("suelto ry=0.4"); await ana.di("suelto rz=2"); await espera(200); await ana.foto("encuadre"); await ana.di("pulsar recorte-usar"); await ana.hasta("foto puesta", v => /avatar-\d+\.\w+\|36$/.test(v.miCara), 6000);
  const gif = path.join(SALIDA, "x.gif"); fs.writeFileSync(gif, Buffer.from("R0lGODlhBAAEAPAAAP8AAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQACgAAACwAAAAABAAEAAACBISPCQUAIfkEAAoAAAAsAAAAAAQABACAAAD/AAAAAgSEjwkFADs=", "base64"));
  await ana.di("encuadrar " + gif); await ana.hasta("un GIF pequeño se queda animado", v => /\.gif\|36$/.test(v.miCara), 6000); await ana.di("cerrar"); const caras = new Set(); for (let i = 0; i < 24; i++) { caras.add((await ana.ver()).extra.color); await espera(45); } ver("y se mueve", caras.size > 1, [...caras]);
});
