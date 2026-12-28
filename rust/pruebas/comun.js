const { spawn } = require("child_process"), fs = require("fs"), path = require("path"), http = require("http");
const [, , EXE, SALIDA] = process.argv, PUERTO = +process.env.PUERTO || 54999;
const espera = ms => new Promise(r => setTimeout(r, ms));
const hijos = [];
let bien = 0, mal = 0;
const ver = (t, v, x) => { v ? bien++ : mal++; console.log((v ? "  ok   " : "  MAL  ") + t + (v || x === undefined ? "" : "  " + JSON.stringify(x))); };
const sql = (q, p = []) => new Promise((res, rej) => {
  const r = http.request({ port: PUERTO, host: "127.0.0.1", path: "/prueba/sql", method: "POST" }, x => { let t = ""; x.on("data", c => t += c).on("end", () => { const o = JSON.parse(t); x.statusCode === 200 ? res(o) : rej(new Error(o.message)); }); });
  r.on("error", rej); r.end(JSON.stringify({ q, p }));
});

class App {
  constructor(n, i, env = {}) {
    this.n = n; this.cola = []; this.datos = path.join(SALIDA, n);
    this.p = spawn(env.EXE || EXE, [], { windowsHide: true, env: { ...process.env, ...env, RESPAWN_URL: "http://127.0.0.1:" + PUERTO, RESPAWN_DATOS: this.datos, RESPAWN_PUERTO: String(PUERTO - 7300 + i), SLINT_BACKEND: "winit-software" } });
    hijos.push(this.p);
    let b = "";
    this.p.stdout.on("data", c => { b += c; let k; while ((k = b.indexOf("\n")) >= 0) { this.cola.shift()?.(b.slice(0, k).trim()); b = b.slice(k + 1); } });
    this.p.stderr.on("data", c => console.log(`[${n}] ${String(c).trim()}`));
    this.p.on("exit", c => { this.fin = c; this.cola.splice(0).forEach(f => f("cerrado " + c)); });
  }
  di(l) { return new Promise((res, rej) => { if (this.fin !== undefined) return rej(new Error(this.n + " cerrado " + this.fin)); this.cola.push(r => /^(mal|cerrado)/.test(r) ? rej(new Error(`${this.n}: ${r}`)) : res(r)); this.p.stdin.write(l + "\n"); }); }
  async ver() { return JSON.parse(await this.di("ver")); }
  async hasta(t, f, ms = 5000) {
    const fin = Date.now() + ms; let v;
    do { v = await this.ver(); if (f(v)) { ver(t, true); return v; } await espera(80); } while (Date.now() < fin);
    const tope = Date.now() + 12000; let tarde = null; while (Date.now() < tope && !tarde) { await espera(200); if (f(await this.ver())) tarde = ((Date.now() - fin + ms) / 1000).toFixed(1) + " s"; }
    ver(t, false, { tarde: tarde || "NUNCA", aviso: v.aviso, error: v.error, pantalla: v.pantalla, lista: v.lista, mensajes: v.mensajes.slice(-4), dialogo: v.dialogo && v.dialogoTitulo, pista: v.pista });
    return v;
  }
  foto(n) { return this.di("foto " + path.join(SALIDA, n + ".png")); }
  async formulario(abrir, campos, boton) {
    await this.di("cerrar"); await this.di("pulsar " + abrir);
    const primero = Object.keys(campos)[0];
    for (let i = 0; i < 60 && !(v => v.dialogo && v.campos.some(c => c.split("|")[1] === (primero || boton)))(await this.ver()); i++) await espera(50);
    for (const [k, v] of Object.entries(campos)) await this.di(`campo ${k}=${v}`);
    await this.di("pulsar " + boton);
  }
}

const probar = f => (async () => {
  fs.rmSync(SALIDA, { recursive: true, force: true }); fs.mkdirSync(SALIDA, { recursive: true });
  const s = spawn(process.execPath, [path.join(__dirname, "servidor.js")], { env: { ...process.env, PUERTO } }); hijos.push(s);
  s.stderr.on("data", c => console.log("[servidor] " + c));
  await new Promise(r => s.stdout.on("data", c => String(c).includes("listo") ? r() : console.log("[servidor] " + c)));
  await f(s);
})().catch(e => { mal++; console.log("FALLO " + e.message); }).finally(() => { hijos.forEach(h => h.kill()); console.log(`TOTAL ${bien} ok, ${mal} mal`); process.exit(mal ? 1 : 0); });
module.exports = { App, ver, sql, espera, probar, SALIDA, PUERTO, fs, path };
