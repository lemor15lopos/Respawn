const { App, WEB, ver, sql, espera, probar } = require("./comun");

probar(async () => {
  const [ana, bru, car] = ["ana", "bru", "car"].map((n, i) => new App(n, i)), todos = [ana, bru, car];
  await Promise.all(todos.map(a => a.hasta("entrada", v => v.pantalla === "entrada", 12000)));
  await ana.di("entrar ana@x.es clave123"); await bru.di("entrar bru@x.es clave123"); await car.di("entrar car@x.es clave123");
  await Promise.all(todos.map(a => a.hasta("entra", v => v.pantalla === "app")));
  const id = async n => (await sql("select id from public.profiles where username=$1", [n]))[0].id, [A, B, C] = [await id("ana"), await id("bru"), await id("car")];
  for (const [a, b] of [[A, B], [A, C]]) await sql("insert into public.friendships(requester,addressee,accepted) values($1,$2,true) on conflict do nothing", [a, b]);
  await ana.hasta("ana ve a sus amigos", v => v.lista.some(x => x.startsWith("bru")) && v.lista.some(x => x.startsWith("car")), 9000);
  for (const a of todos) await a.di("talla 1180 760");

  await ana.di("pulsar abrir:grupo"); let v = await ana.hasta("elegir a quién meter", v => v.campos.some(c => c.includes("g:" + B)) && v.campos.some(c => c.includes("g:" + C))); await ana.foto("nuevo");
  await ana.di("campo titulo=Los tres"); await ana.di(`campo g:${B}=1`); await ana.di(`campo g:${C}=1`); await ana.di("pulsar grupo-crear");
  await ana.hasta("grupo creado y abierto", v => v.titulo === "Los tres" && v.mensajes.some(m => m.includes("ha creado el grupo")), 9000);
  const G = (await sql("select id from public.channels where name='grupo'"))[0].id;
  await bru.hasta("a bru le sale, con aviso", v => v.lista.some(x => x.startsWith("Los tres") && x.includes("(1)")), 9000); await car.hasta("y a car", v => v.lista.some(x => x.startsWith("Los tres")), 9000);
  await bru.di("fila Los tres"); await bru.hasta("bru lo abre", v => v.titulo === "Los tres" && v.miembros.filter(m => /^(ana|bru|car)/.test(m)).length === 3);
  await bru.di("enviar hola a todos"); await ana.hasta("ana lo lee", v => v.mensajes.at(-1) === "bru: hola a todos"); await car.hasta("vista previa con nombre", v => v.previas.some(p => p.includes("bru: hola a todos")));
  await ana.foto("grupo"); await ana.di("menu grupo Los tres"); await ana.hasta("menú del grupo", v => ["Silenciar el grupo", "Añadir gente", "Salir del grupo"].every(x => v.menu.includes(x))); await ana.foto("menu"); await ana.di("cerrar");

  await bru.formulario("grupo:" + G, { titulo: "Cuarteto" }, "grupo-guardar:" + G); await ana.hasta("cambia de nombre para todos", v => v.titulo === "Cuarteto", 9000);
  await ana.di("pulsar grupo:" + G); await ana.hasta("ajustes del grupo", v => v.campos.some(c => c.includes("Miembros — 3"))); await ana.foto("ajustes"); await ana.di("cerrar");
  await ana.di(`pulsar grupo-sacar:${G}:${C}`); await car.hasta("a car le sacan", v => !v.lista.some(x => x.startsWith("Cuarteto")), 9000);
  await ana.di("pulsar grupo-mas:" + G); await ana.hasta("solo quien falta", v => v.campos.some(c => c.includes("g:" + C)) && !v.campos.some(c => c.includes("g:" + B))); await ana.di(`campo g:${C}=1`); await ana.di("pulsar grupo-anadir:" + G);
  await car.hasta("y vuelve", v => v.lista.some(x => x.startsWith("Cuarteto")), 9000);

  if (process.env.SINVOZ !== "1") {
    await ana.di("llamada entrar"); await bru.hasta("suena a bru", v => (v.entrante || "").includes("Cuarteto"), 12000); await car.hasta("y a car", v => (v.entrante || "").includes("Cuarteto"), 12000); await bru.foto("llaman");
    await bru.di("llamada contestar"); await ana.hasta("ana habla con bru", v => v.hablantes.length === 2, 15000); v = await car.ver(); ver("a car le sigue sonando", (v.entrante || "").includes("Cuarteto"), v.entrante);
    await car.di("llamada contestar"); for (const a of todos) await a.hasta("los tres dentro", v => v.hablantes.length === 3, 20000); await ana.foto("llamada");
    await ana.di("llamada colgar"); await bru.hasta("siguen los otros dos", v => v.hablantes.length === 2, 15000); await car.di("llamada colgar"); await bru.di("llamada colgar");
  }
  await ana.di("pulsar grupo-salir:" + G); await ana.hasta("ana sale", v => !v.lista.some(x => x.startsWith("Cuarteto")), 9000);
  ver("queda otro a cargo", (await sql("select owner from public.channels where id=$1", [G]))[0].owner === B);

  await ana.di("fila-miembro " + B).catch(() => 0); await ana.di("pulsar miembro:" + B); await ana.hasta("ficha con todo", v => v.campos.some(c => c.includes("rapido")) && v.campos.some(c => c.includes("En Respawn desde")) && v.campos.some(c => c.includes("apunte")), 9000); await ana.foto("ficha");
  await ana.di("campo apunte=le gusta el ajedrez"); await ana.di("pulsar apunte-guardar:" + B); await espera(500); await ana.di("pulsar miembro:" + B); await ana.hasta("la nota se guarda", v => v.campos.some(c => c.includes("le gusta el ajedrez")), 9000);
  await ana.di("campo rapido=qué tal bru"); await ana.di("pulsar rapido:" + B); await bru.hasta("mensaje rápido", v => v.previas.some(p => p.includes("qué tal bru")), 9000);

  await ana.di("pulsar ajustes:Privacidad"); await ana.hasta("privacidad", v => v.campos.some(c => c.includes("Bloqueados — 0")), 9000); await ana.foto("privacidad"); await ana.di("campo quien=2"); await ana.di("pulsar privacidad-guardar"); await espera(900);
  ver("privacidad guardada", (await sql("select requests from public.privacy where user_id=$1", [A]))[0]?.requests === "nadie"); await ana.di("cerrar");
  await bru.formulario("abrir:amigo", { usuario: "car" }, "buscar"); await car.hasta("solicitud", v => v.lista.some(x => x.startsWith("bru")), 9000);
  await ana.di("pulsar ajustes:Cuenta"); await ana.hasta("cuenta", v => v.campos.some(c => c.includes("clave-guardar")) && v.campos.some(c => c.includes("Este aparato") || c.includes("sesiones-cerrar")), 9000); await ana.foto("cuenta");
  await ana.di("campo clave=mal"); await ana.di("campo nueva=otra-clave-9"); await ana.di("pulsar clave-guardar"); await ana.hasta("no vale con la contraseña mal", v => v.aviso.includes("no es correcta"), 9000);
  await ana.di("campo clave=clave123"); await ana.di("pulsar clave-guardar"); await ana.hasta("contraseña cambiada", v => v.aviso.includes("Contraseña cambiada"), 9000);
  await ana.di("pulsar guia:0"); await ana.hasta("guía", v => v.dialogoTitulo.includes("1 de 6")); await ana.foto("guia"); await ana.di("pulsar guia:4"); await ana.hasta("paso 5", v => v.dialogoTitulo.includes("5 de 6")); await ana.di("pulsar guia:fin"); await ana.hasta("y se cierra", v => !v.dialogo);
  await car.formulario("abrir:borrar-cuenta", { clave: "clave123" }, "cuenta-borrar"); await car.hasta("cuenta borrada", v => v.pantalla === "entrada", 9000);
  ver("sin rastro", (await sql("select count(*)::int n from public.profiles where username='car'"))[0].n === 0);
});
