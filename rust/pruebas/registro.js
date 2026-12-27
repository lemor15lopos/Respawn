const { App, ver, sql, espera, probar } = require("./comun");

probar(async () => {
  const a = new App("ana", 0), cuentas = async () => (await sql("select id from public.profiles where username='nuevo'")).length;
  const pon = async (y, t) => { await a.di(`clic 760 ${y}`); await a.di("texto " + t); };
  await a.hasta("entrada", v => v.pantalla === "entrada", 8000); await a.di("talla 1180 760"); await espera(300); await a.di("clic 880 301"); await espera(300);
  await pon(301, "nuevo"); await pon(384, "nuevo@x.es"); await pon(466, "secreto1"); await a.di("intro");
  await a.hasta("sin repetirla no deja", v => v.error === "Las dos contraseñas no son iguales" && v.pantalla === "entrada"); await a.foto("sin-repetir");
  await a.di("talla 1180 1000"); await espera(300); await a.foto("alta");
  await a.di("talla 1180 760"); await espera(300); await a.di("clic 760 525"); await a.di("texto Secreto"); await a.di("intro"); await espera(400); await a.foto("distinta");
  ver("distinta no deja", (await a.ver()).pantalla === "entrada" && !(await cuentas()));
  for (let i = 0; i < 7; i++) await a.di("borra"); await a.di("texto secreto1"); await a.di("intro");
  await a.hasta("iguales: crea la cuenta y entra", v => v.pantalla === "app", 8000); ver("cuenta creada", await cuentas() === 1);
});
