const { App, ver, sql, espera, probar, PUERTO } = require("./comun");

probar(async () => {
  const ana = new App("ana", 0), bru = new App("bru", 1);
  for (const [a, n] of [[ana, "ana"], [bru, "bru"]]) { await a.hasta("entrada", v => v.pantalla === "entrada", 9000); await a.di(`entrar ${n}@x.es clave123`); await a.hasta(n + " entra", v => v.pantalla === "app"); }
  await ana.formulario("abrir:servidores", { nombre: "Los Pixeles" }, "servidor-crear"); await ana.hasta("servidor", v => v.titulo === "general");
  const [{ id: s }] = await sql("select id from public.servers"), [{ id: b }] = await sql("select id from public.profiles where username='bru'");
  await sql("insert into public.members(server_id,user_id) values($1,$2)", [s, b]); await bru.hasta("bru en el servidor", v => v.servidores.length === 1); await bru.di("servidor Los Pixeles"); await bru.hasta("bru en general", v => v.titulo === "general" && /^Mensaje/.test(v.pista));
  await ana.di("llamada entrar"); await bru.di("llamada entrar"); await bru.hasta("en llamada", v => v.hablantes.includes("ana+!"), 12000);

  for (let i = 0; i < 21; i++) { await ana.di("llamada mudo"); await espera(40); }
  await bru.hasta("tras 21 pulsaciones se ve silenciada al momento", v => v.hablantes.includes("ana+-"), 900);
  await ana.di("llamada mudo"); await bru.hasta("y al activarlo también", v => v.hablantes.includes("ana+!"), 900);
  const cerrada = espera(10500).then(() => bru.ver()); await sql("update public.members set muted_until=now()+interval '4 seconds' where user_id=$1", [b]);
  await bru.hasta("silenciado en el chat", v => /^Estás silenciado hasta/.test(v.pista), 2500); await bru.hasta("vuelve a poder escribir solo", v => /^Mensaje/.test(v.pista), 6000);
  let v = await cerrada; ver("nadie sale de la llamada", v.hablantes.includes("ana+!") && (await ana.ver()).hablantes.includes("bru+!"), v.hablantes);
  await ana.di("llamada mudo"); await ana.di("llamada sordo"); await ana.di("llamada sordo"); await bru.hasta("al volver a oír, el micro sigue como estaba", v => v.hablantes.includes("ana+-"), 900); await ana.di("llamada mudo");

  await fetch(`http://127.0.0.1:${PUERTO}/prueba/cortar`); await ana.hasta("vuelve tras un corte", v => !v.sinConexion, 9000); await espera(9500);
  v = await bru.ver(); ver("un corte del servidor no tira la llamada", v.hablantes.includes("ana+!") && (await ana.ver()).hablantes.includes("bru+!"), [v.hablantes, (await ana.ver()).hablantes]);
  await ana.di("llamada mudo"); await bru.hasta("y los avisos siguen llegando", v => v.hablantes.includes("ana+-"), 1500);
  await ana.di("llamada colgar"); await bru.hasta("al colgar desaparece", v => v.hablantes.length === 1, 3000);
});
