// Los menús: cambios sin guardar, confirmaciones, banear con motivo, ceder el servidor y registro.
const { App, Web, ver, sql, espera, probar } = require("./comun");
const Uno = process.env.WEB ? Web : App;
probar(async () => {
  const [ana, bru] = ["ana", "bru"].map((n, i) => new Uno(n, i));
  await Promise.all([ana, bru].map(async a => { await a.hasta(a.n + ": entrada", v => v.pantalla === "entrada", 20000); await a.di(`entrar ${a.n}@x.es clave123`); await a.hasta(a.n + ": dentro", v => v.pantalla === "app", 12000); }));
  const id = Object.fromEntries((await sql("select id,username from public.profiles")).map(x => [x.username, x.id]));
  await ana.formulario("abrir:servidores", { nombre: "Los Pixeles" }, "servidor-crear"); await ana.hasta("servidor creado", v => v.titulo === "general", 9000);
  const s = (await sql("select id from public.servers"))[0].id, meter = u => sql("insert into public.members(server_id,user_id) values($1,$2)", [s, id[u]]);
  await meter("bru"); await meter("car");
  await ana.hasta("los ve", v => v.miembros.length >= 4, 9000);

  await ana.di("cerrar"); await ana.di("pulsar ajustes:Mi perfil");
  await ana.hasta("mi perfil, sin cambios", v => v.dialogo && !v.extra.cambiado && v.campos.some(c => c.includes("|mote|")));
  await ana.di("campo mote=Ana Dos"); await ana.hasta("avisa de que falta guardar", v => v.extra.cambiado); await espera(300); await ana.foto("barra");
  await ana.di("pulsar ajustes:Cuenta"); await ana.hasta("no deja cambiar de apartado", v => v.extra.insiste && v.campos.some(c => c.includes("|mote|")));
  await espera(300); await ana.foto("insiste"); await ana.di("fuera"); await espera(200); ver("pulsar fuera no lo pierde", (await ana.ver()).dialogo);
  await ana.di("pulsar descartar"); await ana.hasta("descartar vuelve a lo de antes", v => v.dialogo && !v.extra.cambiado && !v.extra.insiste);
  ver("no se ha guardado", !(await sql("select 1 from public.profiles where display_name='Ana Dos'")).length);
  await ana.di("campo mote=Ana Tres"); await ana.di("pulsar yo-guardar"); await ana.hasta("guardado y sin barra", v => !v.extra.cambiado && v.dialogo);
  ver("guardado en la base", (await sql("select 1 from public.profiles where display_name='Ana Tres'")).length === 1);
  await ana.di("pulsar ajustes:Sonidos y avisos"); await ana.hasta("sonidos", v => v.campos.some(c => c.includes("|ver-texto|")));
  await ana.di("campo ver-texto=0"); await ana.hasta("otro cambio", v => v.extra.cambiado); await ana.di("pulsar avisos-guardar"); await ana.hasta("avisos guardados", v => !v.extra.cambiado);
  await ana.di("fuera"); await ana.hasta("sin cambios, fuera cierra", v => !v.dialogo);

  await ana.di("pulsar confirmar:banear:" + id.car);
  await ana.hasta("banear dice a quién y pide el motivo", v => /^Banear a car/i.test(v.dialogoTitulo) && v.campos.some(c => c.includes("|motivo|")) && v.campos.some(c => c.includes("|horas|")));
  await espera(300); await ana.foto("banear"); await ana.di("pulsar nada"); await ana.hasta("cancelar cierra", v => !v.dialogo);
  ver("y no banea", !(await sql("select 1 from public.bans")).length);
  await ana.di("pulsar confirmar:banear:" + id.car); await ana.hasta("otra vez", v => v.dialogo);
  await ana.di("campo motivo=spam de prueba"); await ana.di("acepta motivo"); await ana.hasta("Intro banea", v => !v.dialogo, 8000);
  ver("motivo guardado", (await sql("select reason from public.bans"))[0]?.reason === "spam de prueba", await sql("select * from public.bans"));
  await ana.di("pulsar ajustes:Baneados"); await ana.hasta("se ve el motivo", v => v.campos.some(c => c.includes("spam de prueba")));
  await ana.di("pulsar ajustes:Registro"); await ana.hasta("registro en claro", v => v.campos.some(c => /ha baneado a @car/.test(c)) && v.campos.some(c => /ha creado el canal «general»/.test(c))); await espera(300); await ana.foto("registro");

  await ana.di("pulsar miembro:" + id.bru); await ana.hasta("se le puede ceder", v => v.campos.some(c => c.includes("confirmar:servidor-dar:")));
  await ana.di("pulsar confirmar:servidor-dar:" + id.bru); await ana.hasta("ceder avisa", v => /^Ceder Los Pixeles a bru/i.test(v.dialogoTitulo));
  await ana.di("pulsar servidor-dar:" + id.bru); await ana.hasta("cedido", v => !v.dialogo, 8000);
  ver("la base lo tiene", (await sql("select owner from public.servers"))[0].owner === id.bru);
  await bru.di("servidor Los Pixeles"); await espera(500); await bru.di("pulsar ajustes:General"); await bru.hasta("bru manda", v => v.campos.some(c => c.includes("servidor-borrar")), 8000);
  await ana.di("pulsar ajustes:General"); await ana.hasta("ana ya no", v => v.campos.some(c => c.includes("servidor-salir")) && !v.campos.some(c => c.includes("servidor-borrar")), 8000);
});
