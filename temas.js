// Temas .tema: solo datos (JSON), nunca código. Así nadie puede colar un virus en un tema.
const COLORES = ["fondo","fondo2","panel","texto","suave","acento","acento2"];
const FUENTES = {sistema:"system-ui,sans-serif", mono:"ui-monospace,Consolas,monospace", serif:"Georgia,serif", redonda:"'Trebuchet MS',Verdana,sans-serif"};
const BASE = {nombre:"Neón", fondo:"#0d0f17", fondo2:"#141826", panel:"#1b2033", texto:"#eef0ff", suave:"#8b91b3", acento:"#7c5cff", acento2:"#00e5c3", radio:12, fuente:"sistema", compacto:false};

function validarTema(t){
  if(!t || typeof t!=="object") throw new Error("Archivo de tema no válido");
  const r = {...BASE};
  if(typeof t.nombre==="string") r.nombre = t.nombre.slice(0,30);
  for(const c of COLORES) if(/^#[0-9a-f]{6}$/i.test(t[c])) r[c]=t[c];
  if(Number.isFinite(t.radio)) r.radio = Math.min(24,Math.max(0,t.radio));
  if(Object.hasOwn(FUENTES,t.fuente)) r.fuente=t.fuente;
  r.compacto = t.compacto===true;
  return r;
}
function aplicarTema(t){
  const s = document.documentElement.style;
  for(const c of COLORES) s.setProperty("--"+c,t[c]);
  s.setProperty("--radio",t.radio+"px");
  s.setProperty("--fuente",FUENTES[t.fuente]);
  document.body.classList.toggle("compacto",t.compacto);
}
let tema = BASE;
try{ tema = validarTema(JSON.parse(localStorage.getItem("tema"))); }catch{}
aplicarTema(tema);
function guardarTema(t){ tema=validarTema(t); aplicarTema(tema); try{localStorage.setItem("tema",JSON.stringify(tema))}catch{} }
function ponerImagen(data){ document.documentElement.style.setProperty("--imagen", data?`url("${data}")`:"none"); }
try{ ponerImagen(localStorage.getItem("imagen")); }catch{}
