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
    if (env === true) return;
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
  async aviso() { const f = path.join(this.datos, "aviso.txt"); return fs.existsSync(f) ? fs.readFileSync(f, "utf8") : ""; }
  guardado() { for (const f of fs.readdirSync(this.datos, { recursive: true })) if (/[0-9a-f-]{36}\.json$/.test(f)) return JSON.parse(fs.readFileSync(path.join(this.datos, f), "utf8")); }
  dicho() { const f = path.join(this.datos, "dicho.txt"); return fs.existsSync(f) ? fs.readFileSync(f, "utf8") : ""; }
  async ram() { return +require("child_process").execFileSync("powershell", ["-NoProfile", "-Command", `[int]((Get-Process -Id ${this.p.pid}).PrivateMemorySize64/1MB)`]).toString(); }
  foto(n) { return this.di("foto " + path.join(SALIDA, n + ".png")); }
  async formulario(abrir, campos, boton) {
    await this.di("cerrar"); await this.di("pulsar " + abrir);
    const primero = Object.keys(campos)[0];
    for (let i = 0; i < 60 && !(v => v.dialogo && v.campos.some(c => c.split("|")[1] === (primero || boton)))(await this.ver()); i++) await espera(50);
    for (const [k, v] of Object.entries(campos)) await this.di(`campo ${k}=${v}`);
    await this.di("pulsar " + boton);
  }
}

/// La misma app, en un navegador oculto y mudo.
let navegador = null;
class Web extends App {
  constructor(n, i) { super(n, i, true); this.lista = this.abrir(); }
  async abrir() {
    navegador ||= require(path.join(process.env.MODULOS, "playwright-core")).chromium.launch({ executablePath: process.env.CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe", headless: true, args: ["--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1 , EXCLUDE localhost", "--mute-audio", "--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", "--auto-select-desktop-capture-source=Entire screen"] });
    const guardada = path.join(this.datos, "sesion.json"), base = "http://127.0.0.1:" + PUERTO;
    fs.mkdirSync(path.join(this.datos, "Downloads"), { recursive: true });
    this.c = await (await navegador).newContext({ viewport: { width: 1180, height: 760 }, permissions: ["microphone", "camera", "notifications", "clipboard-read", "clipboard-write"], acceptDownloads: true, storageState: fs.existsSync(guardada) ? guardada : undefined });
    await this.c.addInitScript(u => { window.RESPAWN_URL = u[0]; window.SOLO_RELEVO = u[1]; document.hasFocus = () => false; ServiceWorkerRegistration.prototype.showNotification = async (t, o) => { window.AVISO = t + "\n" + o.body; }; if (window.speechSynthesis) speechSynthesis.speak = x => { window.DICHO = x.text; }; Element.prototype.requestPointerLock = async () => {}; Element.prototype.requestFullscreen = async function () { window.LLENA = this.id; }; }, [base, !!process.env.SOLO_RELEVO]);
    this.w = await this.c.newPage();
    this.w.on("console", m => (m.type() === "error" || process.env.VER) && !/404|400/.test(m.text()) && console.log(`[${this.n}] ${m.text().slice(0, 900)}`));
    this.w.on("pageerror", e => console.log(`[${this.n}] ${String(e.stack || e).slice(0, 1500)}`));
    this.w.on("download", d => d.saveAs(path.join(this.datos, "Downloads", d.suggestedFilename())));
    await this.w.goto(base + "/web/"); await this.w.waitForFunction(() => document.querySelector("#carga").hidden, null, { timeout: 15000 });
  }
  async di(l) {
    await this.lista;
    if (this.fin !== undefined) throw new Error(this.n + " cerrado");
    const [o, ...r] = l.split(" "), x = r.join(" "), w = this.w;
    if (o === "clic") await w.mouse.click(+r[0], +r[1]);
    else if (o === "raton") await w.mouse.move(+r[0], +r[1]);
    else if (o === "texto") await w.keyboard.type(x);
    else if (o === "intro") await w.keyboard.press("Enter");
    else if (o === "borra") await w.keyboard.press("Backspace");
    else if (o === "talla") await w.setViewportSize({ width: +r[0], height: +r[1] });
    else if (o === "foto") await w.screenshot({ path: x });
    else if (o === "salir") { await this.c.storageState({ path: path.join(this.datos, "sesion.json") }); this.fin = 0; await this.c.close(); }
    else {
      const f = ["adjunto", "encuadrar", "tema", "retrato"].includes(o) && { ruta: o === "retrato" ? r.slice(1).join(" ") : x, l: o === "retrato" ? o + " " + r[0] : o };
      const v = await w.evaluate(async ({ l, f }) => {
        const m = await import("./respawn.js?v=prueba");
        return f ? m.orden(f.l, new File([Uint8Array.from(atob(f.b), c => c.charCodeAt(0))], f.n, { type: f.t })) : m.orden(l);
      }, { l, f: f && { l: f.l, n: path.basename(f.ruta), t: { ".png": "image/png", ".jpg": "image/jpeg", ".gif": "image/gif", ".txt": "text/plain" }[path.extname(f.ruta)] || "", b: fs.readFileSync(f.ruta).toString("base64") } });
      if (v.startsWith("mal")) throw new Error(`${this.n}: ${v}`);
      return v;
    }
    return "ok";
  }
  async aviso() { return this.w.evaluate(() => window.AVISO || ""); }
  guardado() { return this.w.evaluate(() => { const k = Object.keys(localStorage).find(k => /[0-9a-f-]{36}\.json$/.test(k)); return k && JSON.parse(localStorage[k]); }); }
  dicho() { return this.w.evaluate(() => window.DICHO || ""); }
  async ram() { const s = await this.c.newCDPSession(this.w); await s.send("Performance.enable"); const m = (await s.send("Performance.getMetrics")).metrics; return Math.round(m.find(x => x.name === "JSHeapUsedSize").value / 1048576); }
}

const probar = f => (async () => {
  fs.rmSync(SALIDA, { recursive: true, force: true }); fs.mkdirSync(SALIDA, { recursive: true });
  const s = spawn(process.execPath, [path.join(__dirname, "servidor.js")], { env: { ...process.env, PUERTO } }); hijos.push(s);
  s.stderr.on("data", c => console.log("[servidor] " + c));
  await new Promise(r => s.stdout.on("data", c => String(c).includes("listo") ? r() : console.log("[servidor] " + c)));
  await f(s);
})().catch(e => { mal++; console.log("FALLO " + e.message); }).finally(async () => { await (await navegador)?.close(); hijos.forEach(h => h.kill()); console.log(`TOTAL ${bien} ok, ${mal} mal`); process.exit(mal ? 1 : 0); });
module.exports = { App: process.env.WEB ? Web : App, Nativa: App, Web, WEB: !!process.env.WEB, ver, sql, espera, probar, SALIDA, PUERTO, fs, path };
