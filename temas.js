// Temas .tema: solo datos (JSON), nunca código. Así nadie puede colar un virus en un tema.
const COLORES = ["fondo","fondo2","panel","texto","suave","acento","acento2"];
const FUENTES = {sistema:"system-ui,sans-serif", mono:"ui-monospace,Consolas,monospace", serif:"Georgia,serif", redonda:"'Trebuchet MS',Verdana,sans-serif"};
const BASE = {nombre:"Neón", fondo:"#0d0f17", fondo2:"#141826", panel:"#1b2033", texto:"#eef0ff", suave:"#8b91b3", acento:"#7c5cff", acento2:"#00e5c3", radio:12, fuente:"sistema", compacto:false, efecto:"ninguno"};
const EFECTOS = ["ninguno","cristal","translucido","synthwave"];

const LISTOS = [{"nombre": "Neón", "fondo": "#0d0f17", "fondo2": "#141826", "panel": "#1b2033", "texto": "#eef0ff", "suave": "#8b91b3", "acento": "#7c5cff", "acento2": "#00e5c3", "radio": 12, "fuente": "sistema", "compacto": false, "efecto": "ninguno"}, {"nombre": "Liquid Glass", "fondo": "#0b1030", "fondo2": "#ffffff", "panel": "#ffffff", "texto": "#ffffff", "suave": "#d5dcff", "acento": "#5ea8ff", "acento2": "#c77dff", "radio": 22, "fuente": "sistema", "compacto": false, "efecto": "cristal"}, {"nombre": "Translúcido", "fondo": "#101418", "fondo2": "#161c22", "panel": "#232c35", "texto": "#f2f5f7", "suave": "#a3b1bd", "acento": "#3d8bfd", "acento2": "#38d9a9", "radio": 12, "fuente": "sistema", "compacto": false, "efecto": "translucido"}, {"nombre": "Synthwave", "fondo": "#12032b", "fondo2": "#1d0a3d", "panel": "#321061", "texto": "#fdeaff", "suave": "#b69ad9", "acento": "#ff2e97", "acento2": "#00e1ff", "radio": 8, "fuente": "redonda", "compacto": false, "efecto": "synthwave"}, {"nombre": "Lava", "fondo": "#140808", "fondo2": "#220d0d", "panel": "#351414", "texto": "#fff1e8", "suave": "#c49a8a", "acento": "#ff3d2e", "acento2": "#ffa600", "radio": 4, "fuente": "redonda", "compacto": false, "efecto": "ninguno"}, {"nombre": "Matrix", "fondo": "#000000", "fondo2": "#06110a", "panel": "#0c2214", "texto": "#b9ffcb", "suave": "#4fa36a", "acento": "#0f9d3a", "acento2": "#39ff6a", "radio": 0, "fuente": "mono", "compacto": true, "efecto": "ninguno"}, {"nombre": "Océano", "fondo": "#06131f", "fondo2": "#0a1f33", "panel": "#11304d", "texto": "#e6f6ff", "suave": "#7fa8c4", "acento": "#0077ff", "acento2": "#00d4ff", "radio": 18, "fuente": "sistema", "compacto": false, "efecto": "ninguno"}];

function validarTema(t){
  if(!t || typeof t!=="object") throw new Error("Archivo de tema no válido");
  const r = {...BASE};
  if(typeof t.nombre==="string") r.nombre = t.nombre.slice(0,30);
  for(const c of COLORES) if(/^#[0-9a-f]{6}$/i.test(t[c])) r[c]=t[c];
  if(Number.isFinite(t.radio)) r.radio = Math.min(24,Math.max(0,t.radio));
  if(Object.hasOwn(FUENTES,t.fuente)) r.fuente=t.fuente;
  r.compacto = t.compacto===true;
  if(EFECTOS.includes(t.efecto)) r.efecto=t.efecto;
  return r;
}
function aplicarTema(t){
  const s = document.documentElement.style;
  for(const c of COLORES) s.setProperty("--"+c,t[c]);
  s.setProperty("--radio",t.radio+"px");
  s.setProperty("--fuente",FUENTES[t.fuente]);
  document.body.classList.toggle("compacto",t.compacto);
  for(const e of EFECTOS) document.body.classList.toggle("fx-"+e,t.efecto===e);
}
let tema = BASE;
try{ tema = validarTema(JSON.parse(localStorage.getItem("tema"))); }catch{}
aplicarTema(tema);
function guardarTema(t){ tema=validarTema(t); aplicarTema(tema); try{localStorage.setItem("tema",JSON.stringify(tema))}catch{} }
function ponerImagen(data){ document.documentElement.style.setProperty("--imagen", data?`url("${data}")`:"none"); }
try{ ponerImagen(localStorage.getItem("imagen")); }catch{}
