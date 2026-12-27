const { App, ver, espera, probar, PUERTO, fs, path } = require("./comun");
const http = require("http"), crypto = require("crypto");

probar(async () => {
  const puerto = PUERTO + 200, cuerpo = Buffer.alloc(3 << 20, 7), h = b => crypto.createHash("sha256").update(b).digest("hex");
  let version = "v99.0.0", huella = h("otra cosa");
  const s = http.createServer((q, r) => q.url === "/x" ? r.end(cuerpo) : r.end(JSON.stringify({ tag_name: version, assets: [{ name: "Respawn-Instalar.exe", size: cuerpo.length, digest: "sha256:" + huella, browser_download_url: `http://127.0.0.1:${puerto}/x` }] }))).listen(puerto, "127.0.0.1");
  process.env.RESPAWN_VERSIONES = `http://127.0.0.1:${puerto}/v`;
  const ana = new App("ana", 0); await ana.hasta("avisa de la versión nueva", v => v.extra.nueva === "99.0.0", 8000); await ana.foto("aviso");
  await ana.di("actualizar"); await ana.hasta("una descarga alterada no se instala", v => v.extra.fallo.includes("dañada"), 8000); ver("ni se guarda", !fs.existsSync(path.join(ana.datos, "instalar.txt")) && !fs.existsSync(path.join(ana.datos, "temporal", "Respawn-Instalar.exe"))); await ana.foto("fallo");
  huella = h(cuerpo); version = "v99.0.1"; const bru = new App("bru", 1); await bru.hasta("avisa", v => v.extra.nueva === "99.0.1", 8000); await bru.di("actualizar");
  const t = path.join(bru.datos, "instalar.txt"); for (let i = 0; i < 60 && !fs.existsSync(t); i++) await espera(100); ver("descarga buena: se instala", fs.existsSync(t) && h(fs.readFileSync(fs.readFileSync(t, "utf8"))) === huella);
  version = "v0.0.1"; const c = new App("car", 2); await c.hasta("entrada", v => v.pantalla === "entrada", 8000); await espera(1500); ver("si ya es la última no molesta", (await c.ver()).extra.nueva === ""); s.close();
});
