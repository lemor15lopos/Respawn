// La misma cuenta en dos aparatos: solo uno puede estar en llamada.
// Con WEB=carpeta y el programa, además prueba el programa contra la web.
const { App, Nativa, Web, ver, sql, espera, probar } = require("./comun");
const mixto = !!process.env.WEB && process.argv[2] !== "web";

probar(async () => {
  const uno = new (mixto ? Nativa : App)("ana", 0), dos = new (mixto ? Web : App)("ana2", 1), bru = new (mixto ? Nativa : App)("bru", 2);
  for (const [a, n] of [[uno, "ana"], [dos, "ana"], [bru, "bru"]]) { await a.hasta("entrada", v => v.pantalla === "entrada", 15000); await a.di(`entrar ${n}@x.es clave123`); await a.hasta("entra", v => v.pantalla === "app", 9000); }
  const id = Object.fromEntries((await sql("select id,username from public.profiles")).map(x => [x.username, x.id]));
  await sql("insert into public.friendships(requester,addressee,accepted) values($1,$2,true)", [id.ana, id.bru]);
  await uno.hasta("amigos", v => v.lista.some(x => x.startsWith("bru")), 9000); await uno.formulario("abrir:servidores", { nombre: "Los Pixeles" }, "servidor-crear"); await uno.hasta("servidor", v => v.titulo === "general");
  const chat = async a => { await a.di("servidor "); await a.hasta("ve a bru", v => v.lista.some(x => x.startsWith("bru")), 9000); await a.di("pulsar abrir:ir"); await a.hasta("Ctrl+K", v => v.dialogoTitulo === "Ir a un chat"); const l = JSON.parse(await a.di("sitios bru")); await a.di("pulsar " + l[0].split("|")[1]); await a.hasta("abre el chat", v => v.titulo === "bru" && !v.dialogo, 9000); };
  await chat(uno); await chat(dos);
  const suya = v => v.hablantes.filter(h => h.startsWith("ana")).length, texto = async () => (await sql("select content from public.messages where content like '📞%' order by id")).map(x => x.content);

  await uno.di("llamada entrar"); await bru.hasta("suena", v => v.entrante === "ana", 9000); await bru.di("llamada contestar");
  await uno.hasta("en llamada", v => v.llamada === "En llamada", 15000); await bru.hasta("oye a ana", v => suya(v) === 1, 15000); await espera(1500);
  for (const [de, a, t] of [[uno, dos, "del primero al segundo"], [dos, uno, "y de vuelta"]]) {
    await a.di("llamada entrar");
    await a.hasta(t + ": entra", v => v.llamada === "En llamada" && v.hablantes.some(h => h.startsWith("bru")), 15000);
    await de.hasta(t + ": el otro sale", v => !v.llamada, 9000);
    await bru.hasta(t + ": bru ve a uno solo", v => v.llamada === "En llamada" && suya(v) === 1, 12000);
  }
  await espera(10000); ver("y sigue diez segundos después", (await bru.ver()).llamada === "En llamada" && suya(await bru.ver()) === 1 && (await uno.ver()).llamada === "En llamada" && !(await dos.ver()).llamada);
  let t = await texto(); ver("un solo mensaje de llamada, en curso", t.length === 1 && t[0].includes("en curso"), t);

  await dos.di("servidor Los Pixeles"); await dos.hasta("otro canal", v => v.titulo === "general", 9000); await dos.di("llamada entrar");
  await uno.hasta("otra llamada en otro aparato también lo saca", v => !v.llamada, 9000); await bru.hasta("y bru se queda esperando", v => v.llamada === "Esperando a alguien", 12000); await bru.di("llamada colgar");
  t = await texto(); ver("el mensaje se cierra", t.length === 1 && /Llamada de \d+ s/.test(t[0]), t);
  await dos.di("llamada colgar"); await dos.hasta("cuelga", v => !v.llamada);

  await uno.di("llamada entrar"); await bru.hasta("vuelve a sonar", v => v.entrante === "ana", 9000); await dos.di("servidor "); await dos.di("pulsar abrir:ir"); await dos.hasta("Ctrl+K", v => v.dialogoTitulo === "Ir a un chat"); await dos.di("pulsar " + JSON.parse(await dos.di("sitios bru"))[0].split("|")[1]); await dos.hasta("chat", v => v.titulo === "bru" && !v.dialogo);
  await dos.di("llamada entrar"); await uno.hasta("cambia mientras suena", v => !v.llamada, 9000); await espera(1500); ver("a bru le sigue sonando", (await bru.ver()).entrante === "ana");
  await dos.di("llamada colgar"); await bru.hasta("deja de sonar", v => !v.entrante, 9000); t = await texto(); ver("sin mensajes de más", t.length === 2 && /perdida/i.test(t[1]), t);
});
