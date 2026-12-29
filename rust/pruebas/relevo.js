// Llamadas por el servidor intermedio. MODO: solo (nada directo), tcp (además sin UDP) o libre (debe ir directa).
const { App, Nativa, Web, ver, sql, espera, probar } = require("./comun"), turn = require("./turn");
const MODO = process.env.MODO || "solo";
if (MODO !== "libre") process.env.SOLO_RELEVO = "1";
probar(async () => {
  const p = (+process.env.PUERTO || 54999) + 9, c = await turn(p, MODO !== "tcp");
  await sql("update public.relevo_config set ice=$1::jsonb,hasta=now()+interval '1 day'", [JSON.stringify(turn.ice(p))]);
  const Bru = process.env.CRUZADA ? Web : App;
  const ana = process.env.CRUZADA ? new Nativa("ana", 0) : new App("ana", 0), bru = new Bru("bru", 1);
  for (const [a, n] of [[ana, "ana"], [bru, "bru"]]) { await a.hasta("entrada", v => v.pantalla === "entrada", 15000); await a.di(`entrar ${n}@x.es clave123`); await a.hasta("entra", v => v.pantalla === "app", 9000); }
  const id = Object.fromEntries((await sql("select id,username from public.profiles")).map(x => [x.username, x.id]));
  await sql("insert into public.friendships(requester,addressee,accepted) values($1,$2,true)", [id.ana, id.bru]);
  for (const [a, o] of [[ana, "bru"], [bru, "ana"]]) { await a.hasta("amigos", v => v.lista.some(x => x.startsWith(o)), 9000); await a.di("pulsar abrir:ir"); await a.hasta("Ctrl+K", v => v.dialogoTitulo === "Ir a un chat"); await a.di("pulsar " + JSON.parse(await a.di("sitios " + o))[0].split("|")[1]); await a.hasta("chat", v => v.titulo === o && !v.dialogo, 9000); }
  const oye = de => v => v.llamada === "En llamada" && v.hablantes.length === 2 && v.hablantes.some(h => h.startsWith(de) && h.includes("+") && h.includes("!"));
  await ana.di("llamada entrar"); await bru.hasta("suena", v => v.entrante === "ana", 9000); await bru.di("llamada contestar");
  await ana.hasta("conectan", v => v.hablantes.length === 2, 15000); await ana.hasta("ana oye a bru", oye("bru"), 15000); await bru.hasta("bru oye a ana", oye("ana"), 15000);
  const antes = c.bytes; await espera(5000); const pasa = c.bytes - antes;
  if (MODO === "libre") ver("si se puede, va directa", pasa < 12000, c); else ver("el sonido pasa por el servidor", pasa > 15000, c);
  if (MODO === "tcp") ver("por TCP", c.tcp >= 2, c);
  await ana.di("llamada pan"); await bru.hasta("le llega la pantalla", v => JSON.stringify(v.videos || v.extra).includes("ana"), 15000); await espera(3000);
  if (MODO !== "libre") ver("y el vídeo", c.bytes - antes > 100000, c);
  await ana.di("llamada colgar"); await bru.di("llamada colgar"); await espera(1500); console.log("  " + JSON.stringify(c)); ver("sin rechazos de clave", !c.malas, c);
});
