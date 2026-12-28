// Uso: MODULOS=<node_modules con playwright-core> PUERTO=57100 node prueba.js <carpeta con la página montada> [pruebas...]
// Abre la página varias veces, siempre oculta y sin sonido, y pasa las señales de una a otra como haría el servidor.
const { chromium } = require((process.env.MODULOS ? process.env.MODULOS + "/" : "") + "playwright-core"), http = require("http"), fs = require("fs"), path = require("path");
const [, , CARPETA, ...cuales] = process.argv, PUERTO = +process.env.PUERTO || 57100;
const espera = ms => new Promise(r => setTimeout(r, ms));
let mal = 0, nombre = ""; const ver = (t, v, x) => { if (!v) mal++; console.log(`  ${v ? "ok   " : "MAL  "}${nombre}: ${t}${v || x === undefined ? "" : "  " + JSON.stringify(x)}`); return v; };
const hasta = async (t, f, ms = 9000) => { let v; for (const z = Date.now(); Date.now() - z < ms;) { v = await f(); if (v === true) return ver(t, true); await espera(60); } return ver(t, false, v); };
const SES = ["11111111-1111-4111-8111-111111111111", "55555555-5555-4555-8555-555555555555", "99999999-9999-4999-8999-999999999999"], TONOS = [500, 900, 1400];
const quita = new Set(); // archivos que no están
const srv = http.createServer((q, s) => {
  const f = decodeURIComponent(q.url.split("?")[0]).replace(/\/$/, "/index.html"), t = { html: "text/html;charset=utf-8", js: "text/javascript", wasm: "application/wasm" }[f.split(".").pop()];
  fs.readFile(path.join(CARPETA, f), (e, d) => { if (e || quita.has(f)) { s.statusCode = 404; return s.end("no está"); } s.setHeader("content-type", t || "application/octet-stream"); s.end(quita.has(f + "!") ? Buffer.from([0, 97, 115, 109, 1, 0, 0, 0, 9, 9]) : d); });
});
// Sin nombres de internet: entre páginas del mismo ordenador bastan los caminos locales.
const ARGS = ["--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1 , EXCLUDE localhost", "--mute-audio", "--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", "--disable-features=WebRtcHideLocalIpsWithMdns", "--autoplay-policy=no-user-gesture-required"];
let nav;

class Sala {
  constructor() { this.p = {}; this.n = {}; this.retira = null; this.lista = []; }
  async abrir(i, antes = "", url = "") {
    const c = await nav.newContext({ permissions: ["microphone", "camera"] }), p = await c.newPage(), ses = SES[i];
    p.on("pageerror", e => ver("sin errores", false, e.message)); p.on("console", m => { if (process.env.HABLA || m.type() === "error") console.log(`    [${i}] ${m.text()}`); });
    await p.exposeFunction("__senal", (de, para, d) => this.pasar(de, para, d));
    await p.addInitScript(`window.CONFIG={ice:[]};addEventListener("DOMContentLoaded",()=>{if(window.F){F.tonos[""]=${TONOS[i]};F.tonos.m2=${TONOS[i] + 150};${antes}}})`);
    await p.goto(`http://127.0.0.1:${PUERTO}/${url}`); await p.waitForFunction(() => window.listo);
    p.ses = ses; p.i = i; this.p[ses] = p; this.lista.push(p); return p;
  }
  pasar(de, para, d) {
    const k = JSON.parse(d); (this.n[de] ??= []).push(k.desc?.type || "cand");
    if (this.retira?.(de, para, k)) return;
    this.p[para]?.evaluate(([de, d]) => window.p?.recibir(de, d), [de, d]).catch(() => {});
  }
  async juntar(...l) {
    await Promise.all(l.map(p => p.evaluate(s => entrar(s), p.ses)));
    await Promise.all(l.map(p => p.evaluate(o => o.forEach(s => window.p.par(s)), l.filter(x => x !== p).map(x => x.ses))));
  }
  async cerrar() { for (const p of this.lista) await p.context().close().catch(() => {}); }
}
const oye = async (p, si, no = []) => { const o = await p.evaluate(() => oye()); return si.every(h => o[h] > .004) && no.every(h => !(o[h] > .004)) || o; };
const fuerza = async (p, h) => { let m = 0; for (let i = 0; i < 3; i++) m = Math.max(m, (await p.evaluate(() => oye()))[h] || 0); return m; };
const ve = async (p, f, c, w) => { const v = await p.evaluate(f => ve(f), f); return v && v.mueve && (!c || v.color === c) && (!w || v.w === w) || v; };
const unidos = (p, n) => p.evaluate(n => Object.values(unidos).filter(Boolean).length === n || unidos, n);

const pruebas = {
  async tres(s) {
    const [a, b, c] = await Promise.all([0, 1, 2].map(i => s.abrir(i))); await s.juntar(a, b, c);
    for (const p of [a, b, c]) await hasta(p.i + " se une a los otros dos", () => unidos(p, 2));
    for (const p of [a, b, c]) await hasta(p.i + " oye a los otros dos y no a sí mismo", () => oye(p, TONOS.filter((_, i) => i !== p.i), [TONOS[p.i]]));
    const niveles = p => p.evaluate(() => JSON.parse(window.p.niveles()));
    await hasta("niveles de todos", async () => { const n = await niveles(a); return n[""] > .2 && n[b.ses] > .1 && n[c.ses] > .1 || n; });
    await b.evaluate(() => p.mudo(true)); await hasta("silenciado no se le oye", () => oye(a, [1400], [900])); await hasta("ni sale su nivel", async () => { const [n, m] = [await niveles(a), await niveles(b)]; return n[b.ses] < .02 && n[c.ses] > .1 && m[""] === 0 || [n, m]; });
    await hasta("aviso de que habla silenciado", () => b.evaluate(() => p.habla_mudo()), 4000);
    await b.evaluate(() => p.mudo(false)); await hasta("vuelve a oírse", () => oye(a, [900, 1400])); await b.evaluate(() => p.habla_mudo()); await espera(1500); ver("sin silenciar no avisa", !await b.evaluate(() => p.habla_mudo()));
    const uno = await fuerza(a, 900); await a.evaluate(s => p.volumen(s, .25), b.ses); await espera(200); const poco = await fuerza(a, 900); ver("al 25 % baja: x" + (poco / uno).toFixed(2), Math.abs(poco / uno - .25) < .08);
    await b.evaluate(() => F.micros.at(-1).k.gain.value = .05); await espera(400); await a.evaluate(s => p.volumen(s, 1), b.ses); const flojo = await fuerza(a, 900); await a.evaluate(s => p.volumen(s, 4), b.ses); await espera(600); const mucho = await fuerza(a, 900); ver("al 400 % sube: x" + (mucho / flojo).toFixed(1), mucho / flojo > 2.5);
    await a.evaluate(s => p.volumen(s, 0), b.ses); await hasta("al 0 % nada", () => oye(a, [1400], [900])); await a.evaluate(s => p.volumen(s, 1), b.ses); await hasta("y vuelve", () => oye(a, [900, 1400]));
    await a.evaluate(() => p.sordo(true)); await hasta("sordo no oye a nadie", () => oye(a, [], TONOS)); await a.evaluate(() => p.sordo(false)); await hasta("y vuelve a oír", () => oye(a, [900, 1400]));
    await hasta("mide la conexión", async () => { const r = await a.evaluate(s => p.red(s), b.ses); return !!r && r[0] < 100 && r[1] === 0 || r; });
    await a.evaluate(s => p.quitar(s), b.ses); await hasta("al quitar a uno, se le deja de oír", () => oye(a, [1400], [900])); await hasta("y el resto sigue", () => oye(c, [500, 900]));
    await c.evaluate(() => { window.p.free(); window.p = null; }); await hasta("colgar lo cierra todo", () => c.evaluate(() => pcs.every(p => p.connectionState === "closed") && !document.querySelector("audio") && F.micros.every(m => m.t.readyState === "ended"))); await hasta("los demás lo ven", () => b.evaluate(s => unidos[s] === false, c.ses), 15000);
  },
  async video(s) {
    const [a, b, c] = await Promise.all([0, 1, 2].map(i => s.abrir(i))); await s.juntar(a, b, c); for (const p of [a, b, c]) await hasta(p.i + " unido", () => unidos(p, 2));
    for (const p of [a, c]) {
      const otros = [a, b, c].filter(x => x !== p), cam = "cam-" + p.ses, pan = "pan-" + p.ses;
      ver(p.i + ": enciende la cámara", await p.evaluate(() => window.p.encender("cam")) && await p.evaluate(() => window.p.emite("cam")));
      await hasta(p.i + ": se ve a sí mismo", () => ve(p, cam, "verde", 640)); for (const o of otros) await hasta(`${p.i}: ${o.i} ve su cámara`, () => ve(o, cam, "verde"));
      ver(p.i + ": comparte la pantalla", await p.evaluate(() => window.p.encender("pan"))); for (const o of otros) { await hasta(`${p.i}: ${o.i} ve su pantalla`, () => ve(o, pan, "rojo")); await hasta(`${p.i}: ${o.i} oye su pantalla`, () => oye(o, [2000, TONOS[p.i]])); }
      const o = otros[0]; ver("sabe que la pantalla suena", await o.evaluate(s => window.p.pantalla_suena(s), p.ses) && !await o.evaluate(s => window.p.pantalla_suena(s), otros[1].ses));
      await o.evaluate(s => window.p.volumen_pantalla(s, 0), p.ses); await hasta("volumen de la pantalla aparte", () => oye(o, [TONOS[p.i]], [2000])); await o.evaluate(s => { window.p.volumen_pantalla(s, 1); window.p.volumen(s, 0); }, p.ses); await hasta("y el de la voz", () => oye(o, [2000], [TONOS[p.i]])); await o.evaluate(s => window.p.volumen(s, 1), p.ses);
      const id = (await o.evaluate(f => ve(f), pan)).id; await p.evaluate(() => window.p.compartir(false)); await hasta("se quita solo el sonido", () => oye(o, [TONOS[p.i]], [2000])); ver("y ya no suena", !await o.evaluate(s => window.p.pantalla_suena(s), p.ses)); ver("sin cortar la imagen", (await o.evaluate(f => ve(f), pan))?.id === id && await ve(o, pan, "rojo") === true);
      await p.evaluate(() => window.p.compartir(true)); await hasta("y vuelve sin pedir nada", () => oye(o, [2000])); ver("una sola petición", await p.evaluate(() => F.pedidos.filter(x => x.pantalla).length) === 1);
      const n = await o.evaluate(() => pintadas); await p.evaluate(() => window.p.apagar("cam")); await hasta("la cámara se apaga", () => o.evaluate(([f, n]) => !voz.medio(f) && pintadas > n, [cam, n])); ver("la pantalla sigue", await ve(o, pan, "rojo") === true); ver("cámara soltada", await p.evaluate(() => F.pistas[0].readyState === "ended"));
      await p.evaluate(() => window.p.encender("cam")); await hasta("y se enciende otra vez", () => ve(o, cam, "verde"));
      await p.evaluate(() => voz.elegir_camara("c2")); await hasta("cambia de cámara en marcha", () => ve(o, cam, "azul")); ver("la vieja se suelta", await p.evaluate(() => F.pistas.filter(t => t.cam && t.readyState === "live").length === 1));
      await p.evaluate(() => { F.unaCamara = 1; voz.elegir_camara("c1"); }); await hasta("también si solo deja abrir una", () => ve(o, cam, "rojo")); await p.evaluate(() => { F.unaCamara = 0; });
      await p.evaluate(() => F.pistas.find(t => !t.cam && t.readyState === "live").dispatchEvent(new Event("ended"))); await hasta("dejar de compartir desde el navegador", async () => await o.evaluate(f => !voz.medio(f), pan) && !await p.evaluate(() => window.p.emite("pan"))); await hasta("se calla la pantalla", () => oye(o, [TONOS[p.i]], [2000]));
      await p.evaluate(() => window.p.apagar("cam"));
    }
    await a.evaluate(() => F.cancela = 1); ver("cancelar la pantalla no es un fallo", await a.evaluate(() => p.encender("pan")) === true && !await a.evaluate(() => p.emite("pan"))); await a.evaluate(() => { F.cancela = 0; F.niega = "NotReadableError"; }); ver("cámara ocupada", await a.evaluate(() => p.encender("cam")) === false);
    await a.evaluate(() => { F.niega = null; F.sinSonido = 1; }); await a.evaluate(() => p.encender("pan")); await hasta("pantalla sin sonido", () => ve(b, "pan-" + a.ses, "rojo")); ver("no suena", !await b.evaluate(s => p.pantalla_suena(s), a.ses)); await a.evaluate(() => { F.sinSonido = 0; p.compartir(true); }); await hasta("se le añade después", () => oye(b, [2000])); await hasta("y sigue viéndose", () => ve(b, "pan-" + a.ses, "rojo"));
    await Promise.all([a, b, c].map(p => p.evaluate(() => { F.niega = null; return window.p.encender("cam"); }))); for (const p of [a, b, c]) for (const o of [a, b, c]) if (o !== p) await hasta(`todos a la vez: ${o.i} ve a ${p.i}`, () => ve(o, "cam-" + p.ses), 20000);
    for (const p of [a, b, c]) await hasta(p.i + " sigue oyendo a todos", () => oye(p, TONOS.filter((_, i) => i !== p.i)));
  },
  async micro(s) {
    const [a, b] = await Promise.all([0, 2].map(i => s.abrir(i))); await s.juntar(a, b); await hasta("se oyen", () => oye(b, [500])); const n = s.n[a.ses].length;
    ver("pide lo que toca", await a.evaluate(() => { const m = F.pedidos[0].audio; return m.echoCancellation && m.noiseSuppression && m.autoGainControl && !m.deviceId; }));
    await a.evaluate(() => voz.elegir("m2", "")); await hasta("cambia de micro en llamada", () => oye(b, [650], [500])); ver("suelta el viejo", await a.evaluate(() => F.micros[0].t.readyState === "ended")); await espera(500); ver("sin volver a negociar", s.n[a.ses].slice(n).every(x => x === "cand"), s.n[a.ses]);
    await a.evaluate(() => { F.tonos.m2 = 700; F.micros.at(-1).t.stop(); F.micros.at(-1).t.dispatchEvent(new Event("ended")); }); await a.evaluate(() => 0); await espera(100);
    await a.evaluate(() => { F.lista = [{ kind: "audioinput", deviceId: "default", label: "Otro", groupId: "g3" }]; navigator.mediaDevices.dispatchEvent(new Event("devicechange")); }); await hasta("al enchufar otro aparato", () => oye(b, [700], [650]));
    await a.evaluate(() => { F.niega = "NotFoundError"; voz.elegir("m9", ""); }); await espera(600); await hasta("si el nuevo falla sigue el de antes", () => oye(b, [700])); ver("y no se queda sin micro", !await a.evaluate(() => p.sin_micro()));
    await a.evaluate(() => { const m = F.micros.findLast(m => m.t.readyState === "live"); m.t.stop(); pcs[0].getSenders(); });
  },
  async sin_micro(s) {
    const [a, b] = await Promise.all([s.abrir(0), s.abrir(2, 'F.niega="NotAllowedError"')]); await s.juntar(a, b); await hasta("oye sin micrófono", () => oye(b, [500])); ver("lo dice", await b.evaluate(() => p.sin_micro())); ver("el otro no lo dice", !await a.evaluate(() => p.sin_micro())); await hasta("unidos", () => unidos(a, 1));
    await b.evaluate(() => { F.niega = null; F.tonos[""] = 1400; p.mudo(false); }); await hasta("al activarlo se le oye", () => oye(a, [1400])); ver("ya tiene", !await b.evaluate(() => p.sin_micro()));
    await s.cerrar(); s.lista = []; const [c, d] = await Promise.all([s.abrir(0, 'F.niega="NotAllowedError"'), s.abrir(2)]); await s.juntar(c, d); await hasta("al revés también", () => oye(c, [1400])); await c.evaluate(() => { F.niega = null; F.tonos[""] = 500; p.mudo(false); }); await hasta("y se le acaba oyendo", () => oye(d, [500]));
  },
  async lento(s) {
    const [a, b] = await Promise.all([s.abrir(0, "F.espera=2500"), s.abrir(2)]); const t = Date.now(); await s.juntar(a, b); await hasta("espera a que se dé permiso", () => oye(b, [500], []), 12000); await hasta("y se oye al otro", () => oye(a, [1400])); console.log("    " + (Date.now() - t) + " ms");
    await s.cerrar(); s.lista = []; const [c, d] = await Promise.all([s.abrir(0, "F.espera=11000"), s.abrir(2)]); await s.juntar(c, d); await hasta("si tarda mucho, entra escuchando", () => oye(c, [1400]), 13000); await hasta("y luego se le oye", () => oye(d, [500]), 12000);
  },
  async pierde(s) {
    const [a, b] = await Promise.all([s.abrir(0), s.abrir(2)]); let n = 0; s.retira = (de, para, k) => k.desc?.type === "offer" && n++ < 1; await s.juntar(a, b); await hasta("primera oferta perdida", () => oye(a, [1400]), 15000);
    n = 0; s.retira = (de, para, k) => k.desc?.type === "answer" && n++ < 1; await a.evaluate(() => p.encender("cam")); await hasta("respuesta perdida al encender la cámara", () => ve(b, "cam-" + a.ses), 15000);
    n = 0; await b.evaluate(() => p.encender("cam")); await hasta("y desde el otro lado", () => ve(a, "cam-" + b.ses), 15000); s.retira = null; await hasta("la voz sigue", () => oye(a, [1400]));
  },
  async vuelve(s) {
    const [a, b] = await Promise.all([s.abrir(0), s.abrir(2)]), cdp = await Promise.all([a, b].map(p => p.context().newCDPSession(p)));
    const red = x => Promise.all(cdp.map(async c => { await c.send("Network.enable"); await c.send("Network.emulateNetworkConditions", { offline: false, latency: 1, downloadThroughput: 1e9, uploadThroughput: 1e9, packetLoss: x }); })); await red(0);
    await s.juntar(a, b); await hasta("se oyen", () => oye(a, [1400])); await hasta("se oyen", () => oye(b, [500]));
    for (const [p, o, t] of [[a, b, 500], [b, a, 1400]]) { await p.evaluate(() => { window.p.free(); }); await espera(300); await p.evaluate(([s, o]) => { entrar(s); window.p.par(o); }, [p.ses, o.ses]); await hasta(p.i + " empieza de cero y se le oye", () => oye(o, [t]), 15000); await hasta(p.i + " oye al otro", () => oye(p, [t === 500 ? 1400 : 500]), 15000); }
    ver("una sola conexión viva", await a.evaluate(() => pcs.filter(p => p.connectionState !== "closed").length) === 1 && await b.evaluate(() => pcs.filter(p => p.connectionState !== "closed").length) === 1);
    await b.evaluate(() => pcs.at(-1).restartIce()); await espera(1500); await hasta("tras reiniciar los caminos", () => oye(a, [1400]));
    await red(100); await hasta("se nota el corte", async () => await a.evaluate(() => Object.values(unidos)[0]) === false || await a.evaluate(() => pcs.at(-1).connectionState), 20000); await espera(3000); await red(0); await hasta("y vuelve solo", async () => await unidos(a, 1) === true && await unidos(b, 1) === true && oye(a, [1400]), 40000);
  },
  async teclas(s) {
    const [a, b] = await Promise.all([s.abrir(0), s.abrir(2)]); await a.evaluate(() => voz.hablar(86, 0)); await s.juntar(a, b); await hasta("unidos", () => unidos(b, 1)); await espera(800); ver("sin pulsar no se le oye", await oye(b, [], [500]) === true); ver("ni sale su nivel", await a.evaluate(() => JSON.parse(p.niveles())[""]) === 0);
    await a.keyboard.down("v"); await hasta("pulsando sí", () => oye(b, [500])); ver("pulsada", await a.evaluate(() => voz.pulsada(86) && !voz.pulsada(87))); await a.keyboard.up("v"); await hasta("al soltar no", () => oye(b, [], [500])); ver("soltada", !await a.evaluate(() => voz.pulsada(86)));
    await a.keyboard.down("v"); await espera(100); await a.evaluate(() => dispatchEvent(new Event("blur"))); await hasta("al irse a otra ventana, tampoco", () => oye(b, [], [500])); await a.keyboard.up("v");
    await a.evaluate(() => voz.hablar(163, 0)); await a.keyboard.down("ControlRight"); await hasta("Ctrl derecho", () => oye(b, [500])); ver("cada lado aparte", await a.evaluate(() => voz.pulsada(17) && voz.pulsada(163) && !voz.pulsada(162))); await a.keyboard.up("ControlRight");
    await a.mouse.move(5, 5); await a.mouse.down({ button: "middle" }); ver("botón del ratón", await a.evaluate(() => voz.pulsada(4))); await a.mouse.up({ button: "middle" }); ver("suelto", !await a.evaluate(() => voz.pulsada(4)));
    await a.evaluate(() => dispatchEvent(new KeyboardEvent("keydown", { key: "ñ", keyCode: 192, code: "Semicolon" }))); const n = await a.evaluate(() => [86, 163, 4, 32, 112, 49, 192, 250].map(voz.nombre_tecla)); ver("nombres: " + n.join(", "), n.join() === "V,CTRL DERECHA,botón central del ratón,BARRA ESPACIADORA,F1,1,Ñ,tecla 250");
    await a.evaluate(() => voz.hablar(0, 0)); await hasta("sin tecla se oye siempre", () => oye(b, [500]));
  },
  async puerta(s) {
    const [a, b] = await Promise.all([s.abrir(0, "F.fuerza=.05"), s.abrir(2)]); await s.juntar(a, b); await hasta("flojo se oye", () => oye(b, [500])); await a.evaluate(() => voz.hablar(0, .1)); await hasta("con umbral, no", () => oye(b, [], [500])); ver("ni sale su nivel", await a.evaluate(() => JSON.parse(p.niveles())[""]) < .001);
    await a.evaluate(() => F.micros.at(-1).k.gain.value = .3); await hasta("más fuerte, sí", () => oye(b, [500])); await a.evaluate(() => { F.micros.at(-1).k.gain.value = .05; }); await hasta("y se vuelve a cerrar", () => oye(b, [], [500])); await a.evaluate(() => voz.hablar(0, .02)); await hasta("cambiar el umbral en marcha", () => oye(b, [500])); ver("con un solo micro abierto", await a.evaluate(() => F.micros.filter(m => m.t.readyState === "live").length) === 1);
  },
  async aisla(s) {
    const [a, b] = await Promise.all([s.abrir(0, "F.habla={ruido:.03}"), s.abrir(2)]); const mide = async () => { const l = await b.evaluate(() => escucha(6000)); return [l[Math.floor(l.length * .08)], l[Math.floor(l.length * .8)]].map(x => +x.toFixed(4)); };
    await a.evaluate(() => voz.limpiar(0)); await s.juntar(a, b); await hasta("unidos", () => unidos(b, 1)); await espera(1500); const [r0, v0] = await mide(); await a.evaluate(() => voz.limpiar(2)); await espera(2500); const [r2, v2] = await mide();
    ver(`tal cual: silencio ${r0}, voz ${v0}; aislando: silencio ${r2}, voz ${v2}`, r0 > .008 && r2 < .0006 && v2 > .02); ver("pide lo que toca", await a.evaluate(() => { const m = F.pedidos.at(-1).audio; return m.echoCancellation && !m.noiseSuppression && !m.autoGainControl; }));
    await a.evaluate(() => voz.hablar(0, .9)); await espera(800); const l = await b.evaluate(() => escucha(3000)); ver("con el umbral por las nubes no pasa nada", l.at(-1) < .001, l.at(-1)); await a.evaluate(() => voz.hablar(0, 0)); await espera(300); ver("y al quitarlo, sí", (await mide())[1] > .02); ver("un solo micro abierto", await a.evaluate(() => F.micros.filter(m => m.t.readyState === "live").length) === 1);
  },
  async notas(s) {
    const a = await s.abrir(0), datos = x => x && { n: x.length, fuerza: Math.sqrt(x.slice(9600, 38400).reduce((a, b) => a + b * b, 0) / 28800), hz: x.slice(9600, 57600).reduce((n, v, i, l) => n + (i && (v >= 0) !== (l[i - 1] >= 0)), 0) / 2 };
    const graba = ms => a.evaluate(async ms => { const g = new voz.Graba(); await new Promise(r => setTimeout(r, ms)); const b = await g.terminar(); return b && [...b]; }, ms), lee = (b, f) => a.evaluate(async ([b, f]) => { const x = await voz[f](new Uint8Array(b)); return x && [...x]; }, [b, f]);
    await a.evaluate(() => new Promise(r => { const g = new voz.Graba(); setTimeout(() => g.terminar().then(r), 1500); })); const b = await graba(2000); ver("graba " + b?.length + " bytes", b?.length > 3000 && String.fromCharCode(...b.slice(0, 4)) === "OggS"); if (process.env.NOTA) fs.writeFileSync(process.env.NOTA, Buffer.from(b));
    ver("suelta el micro", await a.evaluate(() => F.micros.every(m => m.t.readyState === "ended"))); for (const f of ["leer", "leer_todo"]) { const d = datos(await lee(b, f)); ver(`${f}: ${(d?.n / 48000).toFixed(2)} s, ${d?.hz} Hz, fuerza ${d?.fuerza.toFixed(2)}`, d && d.n > 72000 && d.n < 110000 && Math.abs(d.hz - 500) < 8 && Math.abs(d.fuerza - .212) < .03); }
    ver("muy corta, nada", await graba(120) === null); await a.evaluate(() => { F.niega = "NotFoundError"; }); ver("sin micro, nada", await graba(600) === null); await a.evaluate(() => { F.niega = null; });
    for (const tipo of ["audio/webm;codecs=opus", "audio/mp4"]) { const w = await a.evaluate(async tipo => { if (!MediaRecorder.isTypeSupported(tipo)) return null; const r = new MediaRecorder(new MediaStream([tono(700)]), { mimeType: tipo }), t = []; r.ondataavailable = e => t.push(e.data); r.start(); await new Promise(x => setTimeout(x, 1800)); await new Promise(x => { r.onstop = x; r.stop(); }); return [...new Uint8Array(await new Blob(t).arrayBuffer())]; }, tipo); if (!w) { ver("graba " + tipo, false); continue; } for (const f of tipo.includes("webm") ? ["leer", "leer_todo"] : ["leer_todo"]) { const d = datos(await lee(w, f)); ver(`${tipo} con ${f}: ${(d?.n / 48000).toFixed(2)} s, ${d?.hz} Hz`, d && Math.abs(d.hz - 700) < 8 && d.n > 70000); } }
    ver("lo que no es una nota", await lee([1, 2, 3, 4, 5], "leer_todo") === null); const larga = await a.evaluate(async b => { OfflineAudioContext.prototype.decodeAudioData = async () => { throw 1; }; const x = await voz.leer_todo(new Uint8Array(b)); return x?.length; }, b); ver("si el navegador no puede, la lee igual", larga > 72000, larga);
    await s.cerrar(); s.lista = []; const [c, d] = await Promise.all([s.abrir(0), s.abrir(2)]); await s.juntar(c, d); await hasta("en llamada", () => oye(d, [500])); ver("graba a la vez", await c.evaluate(async () => { const g = new voz.Graba(); await new Promise(r => setTimeout(r, 1000)); return (await g.terminar())?.length; }) > 1500); ver("con el mismo micro", await c.evaluate(() => F.micros.length) === 1); await hasta("y la llamada sigue", () => oye(d, [500])); await c.evaluate(() => p.mudo(true)); ver("silenciado también graba", await c.evaluate(async () => { const g = new voz.Graba(); await new Promise(r => setTimeout(r, 1000)); const x = voz.leer(await g.terminar()); return Math.max(...x) > .2; }));
  },
  async sonidos(s) {
    const a = await s.abrir(0); await a.evaluate(() => { window.s = new voz.Sonidos(); }); const n = () => a.evaluate(() => iniciados.length);
    const l = await a.evaluate(async () => { const l = []; for (const e of ["cristal", "madera", "cuencos"]) for (const n of ["mensaje", "mencion", "enviar", "entra", "sale", "silenciar", "activar", "colgar"]) { const t = performance.now(); s.tocar(n, e, .5); l.push(Math.round(performance.now() - t)); } return l; }); await hasta("suenan los 24", async () => await n() === 24 || n()); console.log("    ms en crear cada uno: " + l.join(" ")); ver("ninguno mudo ni fuera de sitio", await a.evaluate(() => iniciados.every(x => x.estado === "running" && x.pico > .005 && x.pico < .7 && x.dura > .8 && x.dura < 6)), await a.evaluate(() => iniciados));
    const t = await a.evaluate(() => { const t = performance.now(); s.repetir("entrante", "cristal", .5); return performance.now() - t; }); console.log("    entrante: " + t.toFixed(0) + " ms"); await espera(5700); ver("se repite a los 5,2 s", await n() === 26, await n()); await a.evaluate(() => s.parar()); await espera(5600); ver("y para", await n() === 26, await n());
    await a.evaluate(() => { s.repetir("saliente", "cristal", .5); s.repetir("entrante", "cristal", .5); }); await espera(6300); ver("solo suena el último", await n() === 28, await n()); await a.evaluate(() => { s.parar(); s.nota(new Float32Array(48000).fill(.1)); }); await hasta("nota", async () => await n() === 29); await a.evaluate(() => { s.nota(new Float32Array(96000).fill(.1)); s.parar_nota(); s.parar_nota(); }); await espera(300); ver("la que se para antes de empezar", await n() === 29, await n());
  },
  async varios(s) {
    const a = await s.abrir(0); const l = await a.evaluate(() => voz.aparatos()); ver("aparatos", JSON.stringify(l) === '[[["m1","Uno"],["m2","Dos"]],[["a1","Altavoz 1"]],[["c1","Cámara 1"]]]', l);
    ver("captura", await a.evaluate(async () => { const i = await voz.captura(), d = i.data; return i.width === 1280 && i.height === 720 && d[0] > 150 && d[1] < 80 && d[3] === 255 && F.pistas.every(t => t.readyState === "ended"); })); await a.evaluate(() => { F.cancela = 1; }); ver("captura cancelada", await a.evaluate(() => voz.captura().then(() => 0, () => 1)) === 1);
    ver("leer en voz alta no falla", await a.evaluate(() => { const l = [], h = speechSynthesis.speak.bind(speechSynthesis); speechSynthesis.speak = u => { l.push(u.text + u.lang); h(u); }; voz.decir("hola"); voz.decir("adiós"); voz.decir(""); return l.join(); }) === "holaes-ES,adióses-ES");
  },
  async sin_limpia(s) {
    for (const [t, f] of [["sin limpia.wasm", "/limpia.wasm"], ["con uno estropeado", "/limpia.wasm!"]]) { quita.add(f); const [a, b] = await Promise.all([s.abrir(0), s.abrir(2)]); await a.evaluate(() => voz.limpiar(2)); await s.juntar(a, b); await hasta(t + " se le oye igual", () => oye(b, [500]), 12000); ver("con lo que quita el navegador", await a.evaluate(() => F.pedidos.at(-1).audio.noiseSuppression === true), await a.evaluate(() => F.pedidos)); quita.clear(); await a.evaluate(() => { voz.limpiar(1); voz.limpiar(2); }); await espera(1500); ver("y al volver a elegirlo se prueba otra vez", await a.evaluate(() => F.pedidos.at(-1).audio.noiseSuppression === false)); await s.cerrar(); s.lista = []; s.p = {}; }
  },
};
// Pase lo que pase, no se queda abierto ningún navegador.
const cerrar = async c => { await nav?.close().catch(() => {}); srv.close(); process.exit(c); };
for (const s of ["SIGINT", "SIGTERM", "SIGBREAK"]) process.on(s, () => cerrar(1));
setTimeout(() => { console.log("SIN TIEMPO en " + nombre); cerrar(1); }, (+process.env.TOPE || 280) * 1000);
(async () => {
  await new Promise((r, m) => srv.on("error", m).listen(PUERTO, "127.0.0.1", r));
  nav = await chromium.launch({ executablePath: process.env.CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe", headless: true, args: ARGS });
  for (const n of cuales.length ? cuales : Object.keys(pruebas)) { nombre = n; quita.clear(); const s = new Sala(), t = Date.now(); try { await pruebas[n](s); } catch (e) { ver("FALLO " + e.message.split("\n").slice(0, 3).join(" "), false); } await s.cerrar(); console.log(`  -- ${n}: ${((Date.now() - t) / 1000).toFixed(1)} s`); }
  console.log(mal ? `${mal} MAL` : "todo bien"); await cerrar(mal ? 1 : 0);
})().catch(e => { console.log("FALLO " + e.message); cerrar(1); });
