// Lo que la base de datos no debe dejar hacer, probado como lo haría alguien con mala idea.
const { ver, sql, probar, PUERTO } = require("./comun.js");
const base = "http://127.0.0.1:" + PUERTO, id = {};
const pide = async (u, m, ruta, b) => { const r = await fetch(base + ruta, { method: m, headers: { "Content-Type": "application/json", ...(u && { Authorization: "Bearer t:" + id[u] }) }, body: b && JSON.stringify(b) }); return { ok: r.ok, v: await r.json() }; };
const rpc = (u, f, b = {}) => pide(u, "POST", "/rest/v1/rpc/" + f, b);
const lee = async (u, q) => (await pide(u, "GET", "/rest/v1/" + q)).v;
const como = async (u, q, p) => { const r = await pide(null, "POST", "/prueba/como", { uid: id[u], q, p }); return r.ok ? r.v : r.v.message; };
const no = (t, r, x) => ver(t, !r.ok && (!x || r.v.message.includes(x)), r.v);
const si = (t, r) => { ver(t, r.ok, r.v); return r.v; };
const vacio = (t, l) => ver(t, Array.isArray(l) && l.length === 0, l);
const amigos = (a, b) => sql("insert into public.friendships(requester,addressee,accepted) values($1,$2,true)", [id[a], id[b]]);
const gente = async g => (await sql("select p.username from public.group_members m join public.profiles p on p.id=m.user_id where channel_id=$1 order by m.id", [g])).map(x => x.username).join();
const lleva = async g => (await sql("select p.username from public.channels c join public.profiles p on p.id=c.owner where c.id=$1", [g]))[0]?.username;

probar(async () => {
  for (const u of ["dan", "eva"]) await pide(null, "POST", "/auth/v1/signup", { email: u + "@x.es", password: "clave123", data: { username: u } });
  for (const p of await sql("select id,username from public.profiles")) id[p.username] = p.id;
  await amigos("ana", "bru"); await amigos("ana", "car"); await amigos("bru", "dan");

  no("sin amigos no hay grupo", await rpc("ana", "create_group", { people: [] }), "Elige");
  no("uno mismo no cuenta", await rpc("ana", "create_group", { people: [id.ana] }), "Elige");
  no("no se mete a quien no es amigo", await rpc("ana", "create_group", { people: [id.bru, id.dan] }), "amigos");
  ver("y no queda nada a medias", (await sql("select count(*)::int n from public.channels"))[0].n === 0);
  no("sin sesión no se crea", await rpc(null, "create_group", { people: [id.bru] }));
  const g = si("crear un grupo", await rpc("ana", "create_group", { people: [id.bru, id.car, id.bru], title: "  Los de siempre " }));
  ver("con quien toca", (await gente(g)).split(",").sort().join() === "ana,bru,car" && await lleva(g) === "ana", await gente(g));
  const c = (await lee("car", "channels?id=eq." + g))[0]; ver("los del grupo lo ven", c?.title === "Los de siempre" && !c.server_id && !c.dm_a, c);
  ver("y quién está", (await lee("bru", "group_members?channel_id=eq." + g)).length === 3);
  ver("mensaje de creación", /^👥 ha creado el grupo con .* y /.test((await lee("bru", "messages?channel_id=eq." + g))[0].content));
  ver("sale en lo último", (await rpc("car", "last_messages")).v.some(x => x.channel_id === g));

  for (const u of ["dan", null]) {
    const q = u || "sin sesión";
    for (const t of ["channels?id=eq." + g, "group_members?channel_id=eq." + g, "messages?channel_id=eq." + g]) { const r = await lee(u, t); ver(`${q} no ve ${t.split("?")[0]}`, !Array.isArray(r) || !r.length, r); }
    no(`${q} no escribe`, await pide(u, "POST", "/rest/v1/messages", { channel_id: g, content: "colado" }));
  }
  ver("fuera no se llama ni se oye", (await rpc("dan", "can_call", { c: g })).v === false && (await rpc("car", "can_call", { c: g })).v === true);
  const sala = (u, q) => como(u, `select set_config('realtime.topic','llamada:${g}',true)`).then(() => como(u, q));
  ver("ni se suben archivos", /row-level/.test(await como("dan", "insert into storage.objects(bucket_id,name) values('archivos',$1)", [`${g}/${id.dan}/x.png`])));
  ver("dentro sí", Array.isArray(await como("car", "insert into storage.objects(bucket_id,name) values('archivos',$1)", [`${g}/${id.car}/x.png`])));
  const m = (await pide("car", "POST", "/rest/v1/messages", { channel_id: g, content: "hola @todos" })).v[0];
  ver("@todos vale en un grupo", m.everyone === true, m);
  no("fuera no se reacciona", await pide("dan", "POST", "/rest/v1/reactions", { message_id: m.id, channel_id: g, emoji: "👍" }));
  no("fuera no se fija", await rpc("dan", "pin_message", { m: m.id, v: true }), "permiso");
  si("dentro sí", await rpc("bru", "pin_message", { m: m.id, v: true }));
  vacio("nadie borra lo de otro", (await pide("ana", "DELETE", "/rest/v1/messages?id=eq." + m.id)).v);

  no("no se entra a mano", await pide("dan", "POST", "/rest/v1/group_members", { channel_id: g, user_id: id.dan }));
  no("ni se mete a otro a mano", await pide("ana", "POST", "/rest/v1/group_members", { channel_id: g, user_id: id.dan }));
  no("ni se echa a mano", await pide("ana", "DELETE", "/rest/v1/group_members?channel_id=eq." + g));
  no("ni se crea a mano", await pide("dan", "POST", "/rest/v1/channels", { name: "x", owner: id.dan }));
  no("ni se cambia a mano", await pide("ana", "PATCH", "/rest/v1/channels?id=eq." + g, { owner: id.bru }));
  no("ni el nombre", await pide("ana", "PATCH", "/rest/v1/channels?id=eq." + g, { title: "otro" }));
  for (const f of [["group_put", { g, people: [id.dan], verb: "x" }], ["friends_of", { u: id.ana }], ["friends", { a: id.ana, b: id.bru }], ["group_mine", { g, manda: true }], ["note", { s: g, a: "x", t: "y" }]]) no("por dentro: " + f[0], await rpc("ana", ...f), "permission denied");
  for (const [f, b] of [["add_to_group", { people: [id.eva] }], ["leave_group", {}], ["kick_from_group", { u: id.bru }], ["give_group", { u: id.dan }], ["edit_group", { title: "mío" }]]) no("desde fuera: " + f, await rpc("dan", f, { g, ...b }), "No estás");
  no("quien no lo lleva no echa", await rpc("bru", "kick_from_group", { g, u: id.car }), "quien lleva");
  no("ni lo pasa", await rpc("bru", "give_group", { g, u: id.bru }), "quien lleva");
  no("ana no mete a quien no es su amigo", await rpc("ana", "add_to_group", { g, people: [id.dan] }), "amigos");
  no("no se pasa a quien no está", await rpc("ana", "give_group", { g, u: id.dan }), "no está");

  si("cambiar nombre y foto", await rpc("bru", "edit_group", { g, title: "Nuevo", icon: id.bru + "/a-1.png" }));
  no("no con la foto de otro", await rpc("bru", "edit_group", { g, title: "Nuevo", icon: id.ana + "/a.png" }), "no vale");
  no("ni con una dirección rara", await rpc("bru", "edit_group", { g, title: "Nuevo", icon: id.bru + "/../../x" }), "no vale");
  si("dejar la que había", await rpc("car", "edit_group", { g, title: "Nuevo", icon: id.bru + "/a-1.png" }));
  ver("sin repetir el aviso", (await sql("select count(*)::int n from public.messages where channel_id=$1 and content like '👥 ha cambiado la imagen%'", [g]))[0].n === 1);

  si("bru mete a dan", await rpc("bru", "add_to_group", { g, people: [id.dan] }));
  ver("dan ve lo anterior", (await lee("dan", "messages?channel_id=eq." + g)).length >= 3);
  si("ana saca a car", await rpc("ana", "kick_from_group", { g, u: id.car }));
  vacio("car ya no ve nada", await lee("car", "messages?channel_id=eq." + g));
  no("ni escribe", await pide("car", "POST", "/rest/v1/messages", { channel_id: g, content: "x" }));
  no("ana no se saca a sí misma", await rpc("ana", "kick_from_group", { g, u: id.ana }), "sal del grupo");
  si("ana se lo pasa a bru", await rpc("ana", "give_group", { g, u: id.bru })); ver("lo lleva bru", await lleva(g) === "bru");
  no("ana ya no manda", await rpc("ana", "kick_from_group", { g, u: id.dan }), "quien lleva");
  si("bru sale", await rpc("bru", "leave_group", { g })); ver("pasa al más antiguo", await lleva(g) === "ana" && await gente(g) === "ana,dan", await gente(g));
  si("ana sale en silencio", await rpc("ana", "leave_group", { g, quiet: true })); ver("sin decirlo", !(await sql("select 1 from public.messages where channel_id=$1 and user_id=$2 and content like '%salido%'", [g, id.ana])).length);
  si("dan sale", await rpc("dan", "leave_group", { g })); vacio("y vacío se borra", await sql("select 1 from public.channels where id=$1", [g]));

  const muchos = await sql("insert into auth.users(id,raw_user_meta_data) select gen_random_uuid(),jsonb_build_object('username','m_'||g) from generate_series(1,10) g returning id"); for (const x of muchos) await sql("insert into public.friendships(requester,addressee,accepted) values($1,$2,true)", [id.eva, x.id]);
  no("como mucho diez", await rpc("eva", "create_group", { people: muchos.map(x => x.id) }), "10 personas"); const h = si("diez justos", await rpc("eva", "create_group", { people: muchos.slice(1).map(x => x.id) })); no("ni uno más después", await rpc("eva", "add_to_group", { g: h, people: [muchos[0].id] }), "10 personas");
  await sql("delete from auth.users where id=$1", [id.eva]); ver("si se borra la cuenta de quien lo lleva, sigue", (await gente(h)).split(",")[0] === await lleva(h) && !(await gente(h)).includes("eva"), await lleva(h));

  const d = si("chat privado", await rpc("ana", "open_dm", { friend: id.bru })), md = (await pide("ana", "POST", "/rest/v1/messages", { channel_id: d, content: "hola @todos" })).v[0]; ver("en un privado @todos no avisa", md.everyone === false);
  si("se puede fijar en un privado", await rpc("bru", "pin_message", { m: md.id, v: true })); no("no lo toca otro", await rpc("car", "pin_message", { m: md.id, v: false }), "permiso");

  si("privacidad", await pide("car", "POST", "/rest/v1/privacy", { requests: "nadie", groups: false }));
  vacio("la de otro no se ve", await lee("ana", "privacy")); no("ni se pone en su nombre", await pide("ana", "POST", "/rest/v1/privacy", { user_id: id.bru, requests: "nadie" }));
  vacio("ni se cambia", (await pide("ana", "PATCH", "/rest/v1/privacy?user_id=eq." + id.car, { requests: "todos" })).v);
  no("no se le pide amistad", await pide("dan", "POST", "/rest/v1/friendships", { requester: id.dan, addressee: id.car }), "row-level"); no("ni se le mete en grupos", await rpc("ana", "create_group", { people: [id.car] }), "no quiere");
  await pide("car", "PATCH", "/rest/v1/privacy?user_id=eq." + id.car, { requests: "conocidos" }); no("un desconocido no puede", await pide("dan", "POST", "/rest/v1/friendships", { requester: id.dan, addressee: id.car }), "row-level");
  const f = si("con un amigo en común sí", await pide("bru", "POST", "/rest/v1/friendships", { requester: id.bru, addressee: id.car }))[0]; ver("la fecha no la pone quien pide", f.since === null, f);
  ver("al aceptar queda la fecha", !!(await pide("car", "PATCH", "/rest/v1/friendships?id=eq." + f.id, { accepted: true })).v[0].since);
  ver("amigos en común", (await rpc("bru", "in_common", { u: id.car })).v.join() === id.ana); await pide("car", "POST", "/rest/v1/blocks", { blocked: id.dan }); vacio("a un bloqueado no se le dicen", (await rpc("dan", "in_common", { u: id.car })).v);
  si("nota", await pide("ana", "POST", "/rest/v1/notes", { about: id.bru, content: "le debo una cena" })); vacio("nadie más la lee", await lee("bru", "notes")); no("ni la falsifica", await pide("bru", "POST", "/rest/v1/notes", { user_id: id.ana, about: id.bru, content: "x" }));
  ver("desde cuándo está", !!(await lee("ana", "profiles?username=eq.bru"))[0].created_at); no("y no se cambia", await pide("bru", "PATCH", "/rest/v1/profiles?id=eq." + id.bru, { created_at: "2001-01-01" }));

  const s = si("servidor", await rpc("ana", "create_server", { n: "Casa" })); await sql("insert into public.members(server_id,user_id) values($1,$2),($1,$3)", [s, id.bru, id.car]); const cs = (await sql("select id from public.channels where server_id=$1", [s]))[0].id;
  no("no lo regala quien no es dueño", await rpc("bru", "transfer_server", { s, u: id.bru }), "creó"); no("ni a quien no está", await rpc("ana", "transfer_server", { s, u: id.dan }), "no está"); no("ni se cambia el dueño a mano", await pide("ana", "PATCH", "/rest/v1/servers?id=eq." + s, { owner: id.bru }));
  await pide("car", "POST", "/rest/v1/messages", { channel_id: cs, content: "spam" }); no("bru no banea", await rpc("bru", "ban_member", { s, u: id.car, reason: "x", hours: 24 }), "permiso");
  si("ana pasa el servidor", await rpc("ana", "transfer_server", { s, u: id.bru })); no("y ya no es suyo", await rpc("ana", "ban_member", { s, u: id.car }), "permiso");
  si("bru banea y borra", await rpc("bru", "ban_member", { s, u: id.car, reason: "spam", hours: 24 })); ver("con motivo y sin sus mensajes", (await lee("bru", "bans?server_id=eq." + s))[0].reason === "spam" && !(await sql("select 1 from public.messages where channel_id=$1", [cs])).length); vacio("ana no ve los baneos", await lee("ana", "bans?server_id=eq." + s));
  si("la versión anterior sigue baneando", await rpc("bru", "ban_member", { s, u: id.ana }));

  await sql("insert into auth.sessions(user_id,user_agent) values($1,'Respawn/5.0.0 (Windows)'),($1,'Mozilla'),($2,'otro')", [id.bru, id.dan]); const se = (await rpc("bru", "my_sessions")).v; ver("solo sus sesiones", se.length === 2 && se.every(x => x.agent !== "otro"), se);
  const de = (await rpc("dan", "my_sessions")).v[0]; await rpc("bru", "end_session", { s: de.id }); ver("no cierra las de otro", (await rpc("dan", "my_sessions")).v.length === 1); await rpc("bru", "end_session", { s: se[0].id }); ver("las suyas sí", (await rpc("bru", "my_sessions")).v.length === 1);
  no("borrar la cuenta pide la contraseña", await rpc("dan", "delete_account", { password: "otra" }), "contraseña"); no("y no tener servidores", await rpc("bru", "delete_account", { password: "clave123" }), "servidores"); no("sin sesión nada", await rpc(null, "delete_account", { password: "clave123" }));
  si("borrarla", await rpc("dan", "delete_account", { password: "clave123" })); vacio("no queda rastro", await sql("select 1 from public.profiles where username='dan'"));
});
