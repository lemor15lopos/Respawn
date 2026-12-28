// Supabase falso para pruebas: PGlite con respawn.sql, la parte de PostgREST que usa la app y tiempo real.
const http = require("http"), fs = require("fs"), path = require("path"), { randomUUID } = require("crypto");
const mod = process.env.MODULOS;
const { PGlite } = require(path.join(mod, "@electric-sql/pglite"));
const { wsServer } = require(path.join(mod, "playwright-core/lib/utilsBundle"));
const base = fs.readFileSync(path.join(__dirname, "falso.sql"), "utf8");
const PUERTO = +process.env.PUERTO || 54999;
const TABLAS = ["messages", "friendships", "reactions", "channels", "categories", "members", "roles", "member_roles", "channel_roles", "group_members"];
const CLAVE = { members: ["server_id", "user_id"], member_roles: ["user_id", "role_id"], channel_roles: ["channel_id", "role_id"] };
const OP = { eq: "=", gt: ">", lt: "<", gte: ">=", lte: "<=", ilike: " ilike ", is: " is " };
const col = c => { if (!/^[a-z_]+$/.test(c)) throw new Error("columna " + c); return `"${c}"`; };
let cortes = false;
const almacen = new Map(), usuarios = new Map(), sockets = new Set(), presentes = new Map();

(async () => {
  const d = new PGlite();
  await d.exec(base);
  await d.exec(fs.readFileSync(path.join(__dirname, "../../base_de_datos/respawn.sql"), "utf8"));
  await d.exec(`create schema prueba; create table prueba.cambios(n serial,t text,op text,a jsonb,b jsonb);
    create function prueba.anota() returns trigger language plpgsql security definer as $$ begin
      insert into prueba.cambios(t,op,a,b) values(tg_table_name,tg_op,case when tg_op<>'DELETE' then to_jsonb(new) end,case when tg_op<>'INSERT' then to_jsonb(old) end); return null; end $$;` +
    TABLAS.map(t => `create trigger prueba after insert or update or delete on public.${t} for each row execute function prueba.anota();`).join(""));

  const como = (uid, q, p = []) => d.transaction(async x => {
    await x.query("select set_config('app.uid',$1,true)", [uid || ""]);
    await x.exec("set local role " + (uid ? "authenticated" : "anon"));
    return (await x.query(q, p)).rows;
  });
  const alta = async u => {
    const id = randomUUID();
    await d.query("insert into auth.users values($1,$2)", [id, { username: u }]);
    usuarios.set(u, id);
    return id;
  };
  const manda = (s, topic, event, payload, ref = null) => s.readyState === 1 && s.send(JSON.stringify({ topic, event, payload, ref }));
  async function reparte() {
    for (const c of (await d.query("delete from prueba.cambios returning *")).rows.sort((a, b) => a.n - b.n)) {
      // Como el de verdad: cada uno recibe lo que puede ver; de lo borrado, solo la clave
      const k = CLAVE[c.t] || ["id"], ven = new Map();
      for (const s of sockets) if (s.temas.has("realtime:vivo") && c.op !== "DELETE" && !ven.has(s.uid)) ven.set(s.uid, (await como(s.uid, `select 1 from public.${c.t} where ${k.map((x, i) => `${x}::text=$${i + 1}`).join(" and ")}`, k.map(x => String(c.a[x])))).length > 0);
      for (const s of sockets) if (s.temas.has("realtime:vivo") && (c.op === "DELETE" || ven.get(s.uid))) manda(s, "realtime:vivo", "postgres_changes", { ids: [1], data: { table: c.t, type: c.op, record: c.a, old_record: c.op === "DELETE" ? Object.fromEntries(k.map(x => [x, c.b[x]])) : c.b } });
    }
  }
  const sesion = id => ({ access_token: "t:" + id, refresh_token: "r:" + id, expires_in: 3600, expires_at: Math.floor(Date.now() / 1000) + 3600, user: { id } });
  async function rest(uid, m, ruta, q, b) {
    if (ruta.startsWith("rpc/")) {
      const f = col(ruta.slice(4)), k = Object.keys(b || {});
      const r = await como(uid, `select to_jsonb(public.${f}(${k.map((x, i) => `${col(x)}=>$${i + 1}`).join(",")})) r`, k.map(x => b[x]));
      const [{ s }] = (await d.query("select proretset s from pg_proc where proname=$1 and pronamespace='public'::regnamespace limit 1", [ruta.slice(4)])).rows;
      return s ? r.map(x => x.r) : r[0]?.r ?? null;
    }
    const p = [], donde = [], t = "public." + col(ruta);
    const v = x => { p.push(x); return "$" + p.length; };
    let cola = "";
    for (const [k, x] of q) {
      if (k === "order") cola += ` order by ${x.split(",").map(y => { const [c, s] = y.split("."); return col(c) + (s === "desc" ? " desc" : ""); })}`;
      else if (k === "limit") cola += " limit " + +x;
      else if (k !== "select") {
        const i = x.indexOf("."), op = x.slice(0, i), y = x.slice(i + 1);
        donde.push(op === "in" ? `${col(k)}::text=any(${v(y.slice(1, -1).split(","))})` : op === "is" ? `${col(k)} is ${y === "true"}` : `${col(k)}${OP[op]}${v(op === "ilike" ? y.replace(/\*/g, "%") : y)}`);
      }
    }
    const w = donde.length ? " where " + donde.join(" and ") : "";
    if (m === "GET") return como(uid, `select ${q.get("select")?.split(",").map(col) ?? "*"} from ${t}${w}${cola}`, p);
    if (m === "DELETE") return como(uid, `delete from ${t}${w} returning *`, p);
    if (m === "PATCH") return como(uid, `update ${t} set ${Object.keys(b).map(k => { const n = v(b[k]); return `${col(k)}=${n}`; })}${w} returning *`, p);
    const filas = [].concat(b), k = Object.keys(filas[0]);
    return como(uid, `insert into ${t}(${k.map(col)}) values ${filas.map(f => `(${k.map(x => v(f[x]))})`)} returning *`, p);
  }

  const claves = new Map();
  const srv = http.createServer(async (req, res) => {
    if (process.env.CORTA && req.method === "PATCH" && (cortes = !cortes)) return req.socket.destroy();
    const u = new URL(req.url, "http://x"), trozos = [];
    if (process.env.WEB && u.pathname.startsWith("/web/")) {
      const f = path.join(process.env.WEB, path.basename(u.pathname) === "web" ? "index.html" : path.basename(u.pathname));
      if (!fs.existsSync(f)) { res.writeHead(404); return res.end(); }
      res.writeHead(200, { "Content-Type": { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".svg": "image/svg+xml", ".png": "image/png", ".woff2": "font/woff2", ".webmanifest": "application/manifest+json" }[path.extname(f)] || "text/plain" });
      return res.end(fs.readFileSync(f));
    }
    for await (const c of req) trozos.push(c);
    const fin = (c, o) => { res.writeHead(c, { "Content-Type": "application/json" }); res.end(JSON.stringify(o)); };
    try {
      if (u.pathname === "/storage/v1/object/perfiles" && req.method === "DELETE") { JSON.parse(Buffer.concat(trozos)).prefixes.forEach(x => almacen.delete(x)); return fin(200, []); }
      const alm = /^\/storage\/v1\/object\/(?:authenticated\/(?=archivos)|public\/(?=perfiles))?(?:archivos|perfiles)\/(.+)$/.exec(u.pathname)?.[1];
      if (alm && req.method === "POST") { almacen.set(alm, Buffer.concat(trozos)); return fin(200, {}); }
      if (alm) { const f = almacen.get(alm); if (!f) return fin(404, { message: "no existe" }); res.writeHead(200); return res.end(f); }
      const b = trozos.length ? JSON.parse(Buffer.concat(trozos)) : null;
      if (u.pathname === "/functions/v1/vista") return fin(200, b.url.includes("nada") ? null : { sitio: "Ejemplo", titulo: "Un título de prueba", texto: "La descripción de la página enlazada, algo larga para que ocupe dos líneas.", foto: "data:image/png;base64," + fs.readFileSync(path.join(__dirname, "../app/ui/bot-portada.png")).toString("base64") });
      if (u.pathname === "/auth/v1/token") {
        if (u.searchParams.get("grant_type") === "refresh_token") return fin(200, sesion(b.refresh_token.slice(2)));
        const id = usuarios.get(b.email.split("@")[0]);
        return id && b.password === (claves.get(b.email.split("@")[0]) ?? "clave123") ? fin(200, sesion(id)) : fin(400, { msg: "Invalid login credentials" });
      }
      if (u.pathname === "/auth/v1/signup") return fin(200, sesion(await alta(b.data.username)));
      if (u.pathname === "/auth/v1/logout") return fin(200, {});
      const uid = /^Bearer t:(.+)$/.exec(req.headers.authorization || "")?.[1];
      if (u.pathname === "/auth/v1/user") {
        const n = [...usuarios].find(x => x[1] === uid)?.[0];
        if (req.method === "PUT") claves.set(n, b.password);
        return n ? fin(200, { id: uid, email: n + "@x.es" }) : fin(401, { msg: "invalid claim" });
      }
      if (u.pathname === "/prueba/cortar") { sockets.forEach(s => s.terminate()); return fin(200, {}); }
      if (u.pathname === "/prueba/sql") { const r = (await d.query(b.q, b.p)).rows; await reparte(); return fin(200, r); }
      if (u.pathname === "/prueba/como") return fin(200, await como(b.uid, b.q, b.p));
      if (!u.pathname.startsWith("/rest/v1/")) return fin(404, { message: "no existe " + u.pathname });
      const r = await rest(uid, req.method, u.pathname.slice(9), u.searchParams, b);
      fin(200, r);
      await reparte();
    } catch (e) { if (process.env.VER) console.log(req.method, req.url, e.message); fin(400, { message: e.message }); }
  });
  new wsServer({ server: srv }).on("connection", s => {
    s.temas = new Map(); s.cupos = new Map(); sockets.add(s);
    const fuera = t => { const k = s.temas.get(t); s.temas.delete(t); if (k && presentes.get(t)?.delete(k)) for (const o of sockets) if (o.temas.has(t)) manda(o, t, "presence_diff", { joins: {}, leaves: { [k]: { metas: [{}] } } }); };
    s.on("close", () => { sockets.delete(s); [...s.temas.keys()].forEach(fuera); });
    s.on("message", x => {
      const m = JSON.parse(x), t = m.topic, p = m.payload;
      if (m.event === "heartbeat") return manda(s, t, "phx_reply", { status: "ok", response: {} }, m.ref);
      if (m.event === "phx_join") {
        s.uid = /^t:(.+)$/.exec(p.access_token || "")?.[1] || s.uid; s.temas.set(t, p.config.presence?.key || randomUUID()); s.cupos.set(t, { n: 5, t: Date.now(), ref: m.ref });
        manda(s, t, "phx_reply", { status: "ok", response: { postgres_changes: p.config.postgres_changes || [] } }, m.ref);
        return manda(s, t, "presence_state", Object.fromEntries([...(presentes.get(t) || [])].map(([k, v]) => [k, { metas: [v] }])));
      }
      if (m.event === "phx_leave") return fuera(t);
      if (m.event === "broadcast") for (const o of sockets) if (o !== s && o.temas.has(t)) manda(o, t, "broadcast", p);
      if (m.event === "presence" && s.temas.has(t)) { // como el de verdad: más de 5 anuncios en 30 s y cierra la sala
        const c = s.cupos.get(t), ya = Date.now(); c.n = Math.min(5, c.n + (ya - c.t) / 6000) - 1; c.t = ya;
        if (c.n < 0) { console.log("cierra " + t); manda(s, t, "phx_close", {}, c.ref); return fuera(t); }
      }
      if (m.event === "presence" && p.event === "track" && s.temas.has(t)) {
        if (!presentes.has(t)) presentes.set(t, new Map());
        presentes.get(t).set(s.temas.get(t), p.payload);
        for (const o of sockets) if (o.temas.has(t)) manda(o, t, "presence_diff", { joins: { [s.temas.get(t)]: { metas: [p.payload] } }, leaves: {} });
      }
    });
  });
  for (const u of ["ana", "bru", "car"]) await alta(u);
  srv.keepAliveTimeout = 65000;
  srv.listen(PUERTO, "127.0.0.1", () => console.log("listo " + PUERTO));
})();
