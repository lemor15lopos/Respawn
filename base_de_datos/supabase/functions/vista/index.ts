// Vista previa de enlaces: la carga el servidor para que la web enlazada no vea la IP de quien lee el chat.
const CORS = { "Access-Control-Allow-Origin": "*", "Access-Control-Allow-Headers": "authorization, apikey, content-type, x-client-info" };
const DIA = 864e5, FOTO = 1_500_000, HTML = 600_000;
type Vista = { sitio: string; titulo: string; texto: string; foto: string };
const hechas = new Map<string, { en: number; v: Vista | null }>(), sesiones = new Map<string, number>(), usos = new Map<string, number[]>();

const ENT: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " };
const limpio = (t: string, n: number) => {
  const x = t.replace(/&(?:#x([\da-f]{1,6})|#(\d{1,7})|(\w+));/gi, (s, h, d, e) => { const c = h ? parseInt(h, 16) : +d; return e ? ENT[e.toLowerCase()] ?? s : c <= 0x10ffff ? String.fromCodePoint(c) : ""; })
    .replace(/[\s\p{Cc}]+/gu, " ").trim();
  return x.length > n ? x.slice(0, n - 1).trimEnd() + "…" : x;
};

function privada(ip: string): boolean {
  if (ip.includes(":")) return !/^[23]/.test(ip) || /^2002:|^2001:0{0,4}:/i.test(ip);
  const [a, b] = ip.split(".").map(Number);
  return a === 0 || a === 10 || a === 127 || a >= 224 || (a === 100 && b >= 64 && b < 128) || (a === 169 && b === 254) || (a === 172 && b >= 16 && b < 32) || (a === 192 && (b === 168 || b === 0)) || (a === 198 && (b === 18 || b === 19));
}
async function segura(u: URL) {
  const h = u.hostname;
  if (!/^https?:$/.test(u.protocol) || u.port || u.username || h.startsWith("[") || /^[\d.]+$/.test(h) || !h.includes(".") || /\.(local|internal|localhost|lan|home|arpa)\.?$/i.test(h)) throw new Error("dirección no permitida");
  const ips = (await Promise.all((["A", "AAAA"] as const).map(t => Deno.resolveDns(h, t).catch(() => [] as string[])))).flat();
  if (ips.some(privada)) throw new Error("dirección no permitida");
}
async function traer(d: string, corte: AbortSignal): Promise<[Response, URL]> {
  let u = new URL(d);
  for (let i = 0; i < 5; i++) {
    await segura(u);
    const r = await fetch(u, { redirect: "manual", signal: corte, headers: { "User-Agent": "Mozilla/5.0 (compatible; LinkPreview/1.0; bot)", "Accept": "text/html,image/*;q=0.9,*/*;q=0.5", "Accept-Language": "es,en;q=0.7" } });
    const a = r.status >= 300 && r.status < 400 && r.headers.get("location");
    if (!a) return [r, u];
    await r.body?.cancel();
    u = new URL(a, u);
  }
  throw new Error("demasiados saltos");
}
async function leer(r: Response, tope: number, corta = false): Promise<Uint8Array> {
  const trozos: Uint8Array[] = []; let n = 0;
  for (const l = r.body!.getReader();;) {
    const { done, value } = await l.read();
    if (done) break;
    trozos.push(value); n += value.length;
    if (n > tope) { await l.cancel(); if (corta) break; throw new Error("demasiado grande"); }
  }
  const b = new Uint8Array(n); let i = 0;
  for (const t of trozos) { b.set(t, i); i += t.length; }
  return b;
}
async function foto(r: Response): Promise<string> {
  const t = (r.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
  if (!r.ok || !/^image\/(png|jpeg|gif|webp)$/.test(t)) { await r.body?.cancel(); return ""; }
  const b = await leer(r, FOTO); let s = "";
  for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768));
  return `data:${t};base64,${btoa(s)}`;
}
async function mirar(d: string): Promise<Vista | null> {
  const corte = AbortSignal.timeout(9000), imagen = (x: string) => traer(x, corte).then(([r]) => foto(r)).catch(() => "");
  const yt = /^https?:\/\/(?:(?:www|m|music)\.)?(?:youtube\.com\/(?:watch|shorts|live|playlist)|youtu\.be\/)/i.test(d);
  if (yt) {
    const [r] = await traer("https://www.youtube.com/oembed?format=json&url=" + encodeURIComponent(d), corte);
    if (!r.ok) return null;
    const o = JSON.parse(new TextDecoder().decode(await leer(r, HTML)));
    return { sitio: "YouTube", titulo: limpio(String(o.title || ""), 160), texto: limpio(String(o.author_name || ""), 100), foto: o.thumbnail_url ? await imagen(String(o.thumbnail_url)) : "" };
  }
  const [r, u] = await traer(d, corte), tipo = r.headers.get("content-type") || "", sitio = u.hostname.replace(/^www\./, "");
  if (tipo.startsWith("image/")) { const f = await foto(r); return f ? { sitio, titulo: "", texto: "", foto: f } : null; }
  if (!r.ok || !/html/.test(tipo)) { await r.body?.cancel(); return null; }
  const b = await leer(r, HTML, true), juego = /charset=["']?([\w-]+)/i.exec(tipo + new TextDecoder("latin1").decode(b.subarray(0, 2048)))?.[1] || "utf-8";
  let h: string; try { h = new TextDecoder(juego).decode(b); } catch { h = new TextDecoder().decode(b); }
  const m = new Map<string, string>();
  for (const [e] of h.matchAll(/<meta\s[^>]{1,4000}>/gi)) {
    const at = (n: string) => { const x = new RegExp(`\\s${n}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, "i").exec(e); return x && (x[1] ?? x[2] ?? x[3]); };
    const k = (at("property") || at("name"))?.toLowerCase(), v = at("content");
    if (k && v && !m.has(k)) m.set(k, v);
  }
  const de = (...k: string[]) => k.map(x => m.get(x)).find(Boolean) || "";
  const titulo = limpio(de("og:title", "twitter:title") || /<title[^>]*>([^<]{1,1000})/i.exec(h)?.[1] || "", 160);
  if (!titulo) return null;
  const f = limpio(de("og:image:secure_url", "og:image", "og:image:url", "twitter:image", "twitter:image:src"), 2000);
  let cara = ""; try { if (f) cara = await imagen(new URL(f, u).href); } catch { /* sin imagen */ }
  return { sitio: limpio(de("og:site_name"), 60) || sitio, titulo, texto: limpio(de("og:description", "twitter:description", "description"), 260), foto: cara };
}
async function quien(auth: string): Promise<string | null> {
  if (!/^Bearer [\w.-]{20,}$/.test(auth)) return null;
  if ((sesiones.get(auth) || 0) > Date.now()) return auth;
  const r = await fetch(Deno.env.get("SUPABASE_URL") + "/auth/v1/user", { headers: { Authorization: auth, apikey: Deno.env.get("SUPABASE_ANON_KEY")! } });
  await r.body?.cancel();
  if (!r.ok) return null;
  if (sesiones.size > 500) sesiones.clear();
  sesiones.set(auth, Date.now() + 3e5);
  return auth;
}

Deno.serve(async req => {
  const fin = (c: number, o: unknown) => new Response(JSON.stringify(o), { status: c, headers: { ...CORS, "Content-Type": "application/json" } });
  if (req.method === "OPTIONS") return new Response("ok", { headers: CORS });
  if (req.method !== "POST") return fin(405, null);
  const yo = await quien(req.headers.get("authorization") || "");
  if (!yo) return fin(401, { message: "Entra en tu cuenta" });
  let url = "";
  try { url = new URL((await req.json()).url).href; } catch { return fin(400, { message: "Enlace no válido" }); }
  if (url.length > 2000) return fin(400, { message: "Enlace no válido" });
  const h = hechas.get(url);
  if (h && Date.now() - h.en < (h.v ? DIA : 6e5)) return fin(200, h.v);
  const u = (usos.get(yo) || []).filter(x => Date.now() - x < 6e4);
  if (u.length >= 80) return fin(429, { message: "Demasiados enlaces seguidos" });
  if (usos.size > 500) usos.clear();
  usos.set(yo, [...u, Date.now()]);
  const v = await mirar(url).catch(() => null);
  if (hechas.size > 60) hechas.delete(hechas.keys().next().value!);
  hechas.set(url, { en: Date.now(), v });
  return fin(200, v);
});
