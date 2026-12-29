// Servidor TURN mínimo para pruebas (RFC 8656): UDP y TCP, solo IPv4, con credencial de larga duración.
const dgram = require("dgram"), net = require("net"), { createHash, createHmac, randomBytes } = require("crypto");
const GALLETA = Buffer.from([0x21, 0x12, 0xa4, 0x42]), USUARIO = "prueba", CLAVE = "secreta", REINO = "respawn";
const llave = createHash("md5").update(`${USUARIO}:${REINO}:${CLAVE}`).digest();
const cuenta = { bytes: 0, reservas: 0, tcp: 0, malas: 0, sueltas: 0 };
const cifra = (ip, p) => { const b = Buffer.alloc(8); b[1] = 1; b.writeUInt16BE(p ^ 0x2112, 2); ip.split(".").forEach((x, i) => b[4 + i] = x ^ GALLETA[i]); return b; };
const descifra = b => [[...b.subarray(4, 8)].map((x, i) => x ^ GALLETA[i]).join("."), b.readUInt16BE(2) ^ 0x2112];
const u32 = n => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b; };
function mensaje(tipo, id, campos, firma) {
  const p = campos.map(([t, v]) => { const c = Buffer.alloc(4 + Math.ceil(v.length / 4) * 4); c.writeUInt16BE(t, 0); c.writeUInt16BE(v.length, 2); v.copy(c, 4); return c; });
  const c = Buffer.alloc(4); c.writeUInt16BE(tipo, 0);
  const b = Buffer.concat([c, GALLETA, id, ...p]); b.writeUInt16BE(b.length - 20 + (firma ? 24 : 0), 2);
  return firma ? Buffer.concat([b, Buffer.from([0, 8, 0, 20]), createHmac("sha1", llave).update(b).digest()]) : b;
}
function leer(b) {
  const c = new Map(); let i = 20, firma = false;
  while (i + 4 <= b.length) {
    const t = b.readUInt16BE(i), n = b.readUInt16BE(i + 2);
    if (t === 8) { const a = Buffer.from(b.subarray(0, i)); a.writeUInt16BE(i + 4, 2); firma = createHmac("sha1", llave).update(a).digest().equals(b.subarray(i + 4, i + 24)); break; }
    c.set(t, b.subarray(i + 4, i + 4 + n)); i += 4 + Math.ceil(n / 4) * 4;
  }
  return { tipo: b.readUInt16BE(0), id: b.subarray(8, 20), c, firma };
}
class Cliente {
  constructor(manda, ip, p) { Object.assign(this, { manda, ip, p, nonce: randomBytes(8).toString("hex"), usos: 0, canales: new Map(), pares: new Map(), permisos: new Set() }); }
  cerrar() { this.s?.close(); this.s = null; }
  async recibe(b) {
    if ((b[0] & 0xc0) === 0x40) { const p = this.canales.get(b.readUInt16BE(0)); if (p && this.s) { const d = b.subarray(4, 4 + b.readUInt16BE(2)); cuenta.bytes += d.length; this.s.send(d, p[1], p[0]); } return; }
    if (b.length < 20 || !b.subarray(4, 8).equals(GALLETA)) return;
    const m = leer(b), { c, id } = m, bien = (x = []) => this.manda(mensaje(m.tipo | 0x100, id, x, m.tipo !== 1)), mal = (n, x = []) => this.manda(mensaje(m.tipo | 0x110, id, [[9, Buffer.from([0, 0, Math.floor(n / 100), n % 100])], ...x]));
    if (m.tipo === 1) return bien([[0x20, cifra(this.ip, this.p)]]);
    if (m.tipo === 0x16) { const [ip, p] = descifra(c.get(0x12)); if (this.s && this.permisos.has(ip)) { cuenta.bytes += c.get(0x13).length; this.s.send(c.get(0x13), p, ip); } return; }
    const pide = [[0x14, Buffer.from(REINO)], [0x15, Buffer.from(this.nonce)]];
    if (!m.firma) { if (c.has(6)) cuenta.malas++; return mal(401, pide); }
    // La clave de un solo uso caduca cada pocas peticiones, para probar que se renueva.
    if (String(c.get(0x15)) !== this.nonce || ++this.usos > 6) { this.usos = 0; this.nonce = randomBytes(8).toString("hex"); pide[1][1] = Buffer.from(this.nonce); return mal(438, pide); }
    if (m.tipo === 3) {
      if (this.s) return mal(437);
      const s = this.s = dgram.createSocket("udp4"); cuenta.reservas++;
      s.on("message", (d, r) => { if (!this.permisos.has(r.address)) return; cuenta.bytes += d.length; const n = this.pares.get(r.address + ":" + r.port); if (n) { const h = Buffer.alloc(4); h.writeUInt16BE(n, 0); h.writeUInt16BE(d.length, 2); this.manda(Buffer.concat([h, d])); } else this.manda(mensaje(0x17, randomBytes(12), [[0x12, cifra(r.address, r.port)], [0x13, d]])); });
      s.on("error", () => {});
      await new Promise(r => s.bind(0, "127.0.0.1", r));
      return bien([[0x16, cifra("127.0.0.1", s.address().port)], [0x20, cifra(this.ip, this.p)], [0xd, u32(600)]]);
    }
    if (!this.s) return mal(437);
    if (m.tipo === 4) { const n = c.get(0xd)?.readUInt32BE() ?? 600; if (!n) { cuenta.sueltas++; this.cerrar(); } return bien([[0xd, u32(n)]]); }
    const [ip, p] = descifra(c.get(0x12));
    if (!ip.startsWith("127.")) return mal(403);
    this.permisos.add(ip);
    if (m.tipo === 9) { const n = c.get(0xc).readUInt16BE(); this.canales.set(n, [ip, p]); this.pares.set(ip + ":" + p, n); }
    bien();
  }
}
/// Devuelve lo que ha pasado por el servidor. `udp: false` imita una red que solo deja navegar.
module.exports = async (puerto, udp = true) => {
  const u = dgram.createSocket("udp4"), clientes = new Map();
  u.on("message", (b, r) => { const k = r.address + ":" + r.port; if (!clientes.has(k)) clientes.set(k, new Cliente(x => u.send(x, r.port, r.address), r.address, r.port)); if (udp) clientes.get(k).recibe(b); });
  u.on("error", () => {});
  await new Promise(r => u.bind(puerto, "127.0.0.1", r));
  net.createServer(s => {
    cuenta.tcp++; let b = Buffer.alloc(0);
    const c = new Cliente(x => s.write(Buffer.concat([x, Buffer.alloc((4 - x.length % 4) % 4)])), "127.0.0.1", s.remotePort);
    s.on("error", () => {}).on("close", () => c.cerrar());
    s.on("data", d => { b = Buffer.concat([b, d]); while (b.length >= 4) { const n = b.readUInt16BE(2) + ((b[0] & 0xc0) === 0x40 ? 4 : 20), t = Math.ceil(n / 4) * 4; if (b.length < t) break; c.recibe(b.subarray(0, n)); b = b.subarray(t); } });
  }).listen(puerto, "127.0.0.1");
  return cuenta;
};
module.exports.ice = p => [{ urls: [`turn:127.0.0.1:${p}?transport=udp`, `turn:127.0.0.1:${p}?transport=tcp`], username: USUARIO, credential: CLAVE }];
