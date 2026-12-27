// Temas .tema: solo datos (JSON), nunca código. Así nadie puede colar un virus en un tema.
const COLORES = ["fondo","fondo2","panel","texto","suave","acento","acento2"];
const FUENTES = {respawn:"'Onest Variable',system-ui,sans-serif", sistema:"system-ui,sans-serif", mono:"ui-monospace,Consolas,monospace", serif:"Georgia,serif", redonda:"'Trebuchet MS',Verdana,sans-serif"};
const BASE = {nombre:"Neón", fondo:"#0d0f17", fondo2:"#141826", panel:"#1b2033", texto:"#eef0ff", suave:"#8b91b3", acento:"#7c5cff", acento2:"#00e5c3", radio:14, fuente:"respawn", compacto:false, efecto:"ninguno"};
const EFECTOS = ["ninguno","cristal","translucido","synthwave"];
const NOMBRES = {fondo:"Fondo",fondo2:"Barras",panel:"Botones",texto:"Texto",suave:"Texto suave",acento:"Principal",acento2:"Secundario",
  ninguno:"Ninguno",cristal:"Cristal",translucido:"Translúcido",synthwave:"Synthwave",respawn:"Respawn",sistema:"Del sistema",mono:"Monoespaciada",serif:"Con serifa",redonda:"Redonda"};

const LISTOS = [{"nombre": "Neón", "fondo": "#0d0f17", "fondo2": "#141826", "panel": "#1b2033", "texto": "#eef0ff", "suave": "#8b91b3", "acento": "#7c5cff", "acento2": "#00e5c3", "radio": 12, "fuente": "respawn", "compacto": false, "efecto": "ninguno"}, {"nombre": "Liquid Glass", "fondo": "#0b1030", "fondo2": "#ffffff", "panel": "#ffffff", "texto": "#ffffff", "suave": "#d5dcff", "acento": "#5ea8ff", "acento2": "#c77dff", "radio": 22, "fuente": "respawn", "compacto": false, "efecto": "cristal"}, {"nombre": "Translúcido", "fondo": "#101418", "fondo2": "#161c22", "panel": "#232c35", "texto": "#f2f5f7", "suave": "#a3b1bd", "acento": "#3d8bfd", "acento2": "#38d9a9", "radio": 12, "fuente": "respawn", "compacto": false, "efecto": "translucido"}, {"nombre": "Synthwave", "fondo": "#12032b", "fondo2": "#1d0a3d", "panel": "#321061", "texto": "#fdeaff", "suave": "#b69ad9", "acento": "#ff2e97", "acento2": "#00e1ff", "radio": 8, "fuente": "redonda", "compacto": false, "efecto": "synthwave"}, {"nombre": "Lava", "fondo": "#140808", "fondo2": "#220d0d", "panel": "#351414", "texto": "#fff1e8", "suave": "#c49a8a", "acento": "#ff3d2e", "acento2": "#ffa600", "radio": 4, "fuente": "redonda", "compacto": false, "efecto": "ninguno"}, {"nombre": "Matrix", "fondo": "#000000", "fondo2": "#06110a", "panel": "#0c2214", "texto": "#b9ffcb", "suave": "#4fa36a", "acento": "#0f9d3a", "acento2": "#39ff6a", "radio": 0, "fuente": "mono", "compacto": true, "efecto": "ninguno"}, {"nombre": "Océano", "fondo": "#06131f", "fondo2": "#0a1f33", "panel": "#11304d", "texto": "#e6f6ff", "suave": "#7fa8c4", "acento": "#0077ff", "acento2": "#00d4ff", "radio": 18, "fuente": "respawn", "compacto": false, "efecto": "ninguno"},
{nombre:"Claro", fondo:"#ffffff", fondo2:"#eef0f6", panel:"#dfe3ee", texto:"#1a1d2b", suave:"#5a6180", acento:"#5b3df0", acento2:"#00806c", radio:12, fuente:"respawn", compacto:false, efecto:"ninguno"},
{nombre:"Medianoche", fondo:"#000000", fondo2:"#0a0a0f", panel:"#191924", texto:"#e9e9f2", suave:"#8f8fa6", acento:"#6d5cff", acento2:"#5fd4ff", radio:10, fuente:"respawn", compacto:false, efecto:"ninguno"}];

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
  const n=parseInt(t.fondo.slice(1),16); document.body.classList.toggle("claro",t.efecto!=="cristal" && (n>>16)*.3+(n>>8&255)*.59+(n&255)*.11>150);
  for(const e of EFECTOS) document.body.classList.toggle("fx-"+e,t.efecto===e);
}
let tema = BASE;
try{ tema = validarTema(JSON.parse(localStorage.getItem("tema"))); }catch{}
aplicarTema(tema);
function guardarTema(t){ tema=validarTema(t); aplicarTema(tema); try{localStorage.setItem("tema",JSON.stringify(tema))}catch{} }

/* Imagen de fondo de toda la app. Se guarda solo en este dispositivo */
const FONDO = {imagen:null, oscuro:35, borroso:0, paneles:72, ajuste:"cover"};
const AJUSTES = {cover:"Llenar la ventana", contain:"Ver entera", auto:"Repetir en mosaico"};
function validarFondo(f){
  const r={...FONDO}, n=(v,min,max,d)=>Number.isFinite(v)?Math.min(max,Math.max(min,v)):d;
  // Solo imágenes incluidas en el propio dato: un tema ajeno no puede cargar nada de internet
  if(typeof f?.imagen==="string" && f.imagen.length<4e6 && /^data:image\/(webp|png|jpeg|gif);base64,[A-Za-z0-9+/]+=*$/.test(f.imagen)) r.imagen=f.imagen;
  r.oscuro=n(f?.oscuro,0,90,r.oscuro); r.borroso=n(f?.borroso,0,30,r.borroso); r.paneles=n(f?.paneles,15,100,r.paneles);
  if(Object.hasOwn(AJUSTES,f?.ajuste)) r.ajuste=f.ajuste;
  return r;
}
let fondo={...FONDO}, imagenPuesta=null;
function aplicarFondo(){
  const e=document.documentElement.style, b=document.body.classList;
  if(imagenPuesta!==fondo.imagen){ imagenPuesta=fondo.imagen; e.setProperty("--imagen",fondo.imagen?`url("${fondo.imagen}")`:"none"); }
  e.setProperty("--oscuro",fondo.oscuro+"%"); e.setProperty("--borroso",fondo.borroso+"px"); e.setProperty("--alfa",fondo.paneles+"%"); e.setProperty("--ajuste",fondo.ajuste);
  b.toggle("con-fondo",!!fondo.imagen);
}
let guardaFondo;
function guardarFondo(cambios,alFallar){
  fondo=validarFondo({...fondo,...cambios}); aplicarFondo(); clearTimeout(guardaFondo);
  guardaFondo=setTimeout(()=>{ try{ localStorage.removeItem("imagen"); localStorage.setItem("fondo",JSON.stringify(fondo)); }catch{ alFallar?.(); } },250);
}
try{ fondo=validarFondo(JSON.parse(localStorage.getItem("fondo"))||{imagen:localStorage.getItem("imagen")}); }catch{}
aplicarFondo();

// Reduce la foto a un tamaño razonable antes de guardarla
async function prepararFondo(f){
  if(!/^image\/(png|jpeg|gif|webp)$/.test(f.type) || f.size>40*1024*1024) throw new Error("Elige una imagen PNG, JPG, GIF o WEBP de 40 MB como máximo");
  let b=f;
  if(f.type!=="image/gif" || f.size>2*1024*1024){
    const i=await createImageBitmap(f), k=Math.min(1,1920/Math.max(i.width,i.height)), c=document.createElement("canvas");
    c.width=Math.round(i.width*k); c.height=Math.round(i.height*k); c.getContext("2d").drawImage(i,0,0,c.width,c.height); i.close();
    b=await new Promise(r=>c.toBlob(r,"image/webp",.82));
  }
  return new Promise((r,x)=>{ const l=new FileReader(); l.onload=()=>r(l.result); l.onerror=()=>x(new Error("No se pudo leer la imagen")); l.readAsDataURL(b); });
}
function hsl(h,s,l){ const a=s*Math.min(l,1-l), f=n=>{ const k=(n+h/30)%12; return Math.round(255*(l-a*Math.max(-1,Math.min(k-3,9-k,1)))).toString(16).padStart(2,"0"); }; return "#"+f(0)+f(8)+f(4); }
// Busca los dos tonos que más destacan en la imagen y monta un tema con ellos
async function temaDeImagen(data){
  const img=new Image(); img.src=data; await img.decode();
  const c=document.createElement("canvas"); c.width=c.height=72; const g=c.getContext("2d",{willReadFrequently:true}); g.drawImage(img,0,0,72,72);
  const d=g.getImageData(0,0,72,72).data, tonos=new Array(24).fill(0);
  for(let i=0;i<d.length;i+=4){
    const [r,v,a]=[d[i]/255,d[i+1]/255,d[i+2]/255], M=Math.max(r,v,a), m=Math.min(r,v,a), x=M-m; if(x<.08) continue;
    const h=(M===r?((v-a)/x+6)%6:M===v?(a-r)/x+2:(r-v)/x+4)*60; tonos[Math.floor(h/15)%24]+=x*x*M;
  }
  const orden=tonos.map((p,k)=>[p,k]).sort((a,b)=>b[0]-a[0]), hay=orden[0][0]>0, lejos=(a,b)=>Math.min(Math.abs(a-b),24-Math.abs(a-b))>=4;
  const k1=hay?orden[0][1]:17, h=k1*15+7, k2=orden.find(x=>x[0]>orden[0][0]*.08 && lejos(x[1],k1))?.[1], h2=k2===undefined?(h+150)%360:k2*15+7, s=hay?1:.15;
  return {...tema,nombre:"Mi imagen",fondo:hsl(h,.34*s,.065),fondo2:hsl(h,.30*s,.115),panel:hsl(h,.27*s,.18),texto:hsl(h,.5*s,.96),suave:hsl(h,.22*s,.70),acento:hsl(h,.72*s,.56),acento2:hsl(h2,.8*s,.62),efecto:"ninguno"};
}
