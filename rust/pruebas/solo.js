// Al quedarse uno solo, la llamada espera (3 minutos; 20 s en las pruebas) y luego saca.
const { App, ver, sql, espera, probar } = require("./comun");
probar(async () => {
  const ana = new App("ana", 0), bru = new App("bru", 1);
  for (const [a, n] of [[ana, "ana"], [bru, "bru"]]) { await a.hasta("entrada", v => v.pantalla === "entrada", 15000); await a.di(`entrar ${n}@x.es clave123`); await a.hasta("entra", v => v.pantalla === "app", 9000); }
  const id = Object.fromEntries((await sql("select id,username from public.profiles")).map(x => [x.username, x.id]));
  await sql("insert into public.friendships(requester,addressee,accepted) values($1,$2,true)", [id.ana, id.bru]);
  for (const [a, o] of [[ana, "bru"], [bru, "ana"]]) { await a.hasta("amigos", v => v.lista.some(x => x.startsWith(o)), 9000); await a.di("pulsar abrir:ir"); await a.hasta("Ctrl+K", v => v.dialogoTitulo === "Ir a un chat"); await a.di("pulsar " + JSON.parse(await a.di("sitios " + o))[0].split("|")[1]); await a.hasta("chat", v => v.titulo === o && !v.dialogo, 9000); }
  const texto = async () => (await sql("select content from public.messages where content like '📞%' order by id")).map(x => x.content), solo = v => v.llamada === "Esperando a alguien" && v.hablantes.length === 1, junta = v => v.llamada === "En llamada" && v.hablantes.length === 2;

  await ana.di("llamada entrar"); await bru.hasta("suena", v => v.entrante === "ana", 9000); await bru.di("llamada rechazar");
  await ana.hasta("si rechaza, quien llama se queda esperando", solo, 9000); await espera(1500);
  await bru.di("llamada entrar"); await ana.hasta("y puede entrar después", junta, 15000); await bru.hasta("los dos dentro", junta, 15000);
  let t = await texto(); ver("sin llamada repetida", t.length === 2 && t.some(x => /en curso/.test(x)), t);
  await espera(3000); await bru.di("llamada colgar"); await ana.hasta("quien queda, espera", solo, 9000); await ana.foto("solo"); ver("sin tiempo corriendo", !(await ana.ver()).extra.tiempo);
  await espera(8000); await bru.di("llamada entrar"); await ana.hasta("al volver sigue la llamada", junta, 15000); await espera(16000); ver("acompañada no caduca", junta(await ana.ver()));
  await bru.di("llamada colgar"); const desde = Date.now(); await ana.hasta("queda sola otra vez", solo, 9000); await espera(13000); ver("aún espera", solo(await ana.ver()));
  await ana.hasta("y al final la saca", v => !v.llamada && /no se ha unido nadie/.test(v.aviso), 14000); const s = (Date.now() - desde) / 1000; ver("a su hora", s > 18 && s < 25, s);
  t = await texto(); const d = +/Llamada de (\d+) s/.exec(t.join())?.[1]; ver("la duración no cuenta la espera final", d > 20 && d < 50, t);
});
