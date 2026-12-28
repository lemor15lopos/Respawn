const $ = s => document.querySelector(s);
// El texto de los usuarios se inserta siempre como texto, nunca como HTML
function el(tag, props={}, ...hijos){ const e=Object.assign(document.createElement(tag),props); e.append(...hijos); return e; }
const boton = (txt, fn, cls="sec") => el("button",{type:"button",textContent:txt,className:cls,onclick:fn});
function botonIcono(ic,titulo,fn,cls="plano"){
  const b=el("button",{type:"button",className:cls,title:titulo,onclick:fn},icono(ic)); b.setAttribute("aria-label",titulo); return b;
}
const interruptor=(t,detalle,checked,fn)=>el("label",{className:"linea"},el("input",{type:"checkbox",checked,onchange:fn}),el("span",{},t,...(detalle?[el("small",{textContent:detalle})]:[])));
const renglon=(delante,t,detalle,fn,...extra)=>el("div",{className:"renglon"},el("button",{type:"button",className:"sec",onclick:fn,disabled:!fn},delante,el("span",{},el("b",{className:"corto",textContent:t}),...(detalle?[el("small",{className:"corto",textContent:detalle})]:[])),icono(fn?"derecha":"candado")),...extra);
const subtitulo=t=>el("h3",{textContent:t});
const MAX = 50*1024*1024, PAGINA = 50, LARGO = 2000;
const ESTADOS = {online:"En línea",ausente:"Ausente",ocupado:"Ocupado",invisible:"Invisible"};
const guardado = {
  leer(k,def){ try{ return JSON.parse(localStorage.getItem(k))??def; }catch{ return def; } },
  poner(k,v){ try{ localStorage.setItem(k,JSON.stringify(v)); }catch{} }
};
for(const [id,ic] of Object.entries({menu:"menu",llamar:"telefono",buscar:"buscar",silenciar:"campana","ver-fijados":"fijar","ver-miembros":"amigos",adjuntar:"clip",captura:"pantalla",voz:"micro",cara:"cara",mandar:"enviar"})){
  const b=document.getElementById(id); b.append(icono(ic)); b.setAttribute("aria-label",b.title);
}
const noIguales = () => { const mal=!$("#campo-repite").hidden && $("#repite").value!==$("#clave").value; $("#iguales").textContent=mal&&$("#repite").value?"Todavía no coinciden":""; return mal; };
$("#clave").oninput=$("#repite").oninput=noIguales;
document.querySelectorAll("#login [data-ic]").forEach(x=>x.prepend(icono(x.dataset.ic)));
document.querySelectorAll("#login .secreto").forEach(x=>{
  const i=x.firstChild, b=el("button",{type:"button",className:"plano",title:"Ver la contraseña",onclick:()=>{ const ver=i.type==="password"; i.type=ver?"text":"password"; b.title=ver?"Ocultar la contraseña":"Ver la contraseña"; b.replaceChildren(icono(ver?"ojo-no":"ojo")); }},icono("ojo")); x.append(b);
});
function modoLogin(crear){
  $("#saludo").textContent=crear?"Crea tu cuenta":"¡Hola otra vez!"; $("#lema").textContent=crear?"Es gratis y se tarda un minuto":"Entra para seguir donde lo dejaste";
  $("#campo-usuario").hidden=!crear; $("#usuario").required=crear; $("#campo-repite").hidden=!crear; $("#repite").required=crear; $("#repite").value=""; noIguales(); $("#acceder").textContent=crear?"Crear cuenta":"Entrar";
  $("#modo-entrar").className=crear?"sec":""; $("#modo-crear").className=crear?"":"sec";
  $("#clave").autocomplete=crear?"new-password":"current-password"; $("#aviso").textContent="";
}
$("#modo-entrar").onclick=()=>modoLogin(false);
$("#modo-crear").onclick=()=>modoLogin(true);

if(!window.supabase || !window.CONFIG || CONFIG.url.includes("SU-PROYECTO")){
  $("#login").hidden=false;
  $("#aviso").textContent = window.supabase ? "Falta configurar config.js (ver LEEME.md)" : "Sin conexión";
  $("#login").onsubmit = e=>e.preventDefault();
} else iniciar();

function iniciar(){
const db = supabase.createClient(CONFIG.url, CONFIG.key);
let srv, tel, huellaVoz="", refresco, yo, canal=null, vista="amigos", vivo, avisador, caidas=0, sala=null, turno=0, pendientes=[], grabadora=null;
let respuesta=null, hayMas=false, cargando=false, visto=0, conectado=false, amistades=null, amistadesEn=0;
let servidores=[], indice=new Map();   // indice: canal -> fila de channels
const perfiles=new Map(), enLinea=new Map(), sinLeer=new Map(), mensajes=new Map(), adjuntos=new Map(), borradores=new Map(), citados=new Map(), escribiendo=new Map();
const huellas=new Map(), enVoz=new Map(); // canal -> huella, huella -> quién está hablando ahí
const reacciones=new Map(), bloqueados=new Set(), destapados=new Set(); // mensaje -> Map(id de reacción -> {emoji,u})
let hayReacciones=false, hayBloqueos=false; // falso si la base de datos aún no tiene respawn.sql
const silenciados=new Set(guardado.leer("silenciados",[]));
const ERRORES=[[/invalid login credentials/i,"Correo o contraseña incorrectos"],[/already registered/i,"Ese correo ya tiene cuenta"],[/email not confirmed/i,"Confirma primero tu correo"],
  [/rate limit|too many/i,"Demasiados intentos. Espera un poco"],[/row-level security|permission denied/i,"No tienes permiso para hacer eso"],[/failed to fetch|networkerror/i,"No hay conexión con el servidor"],
  [/database error saving new user/i,"Ese nombre de usuario ya está cogido"],[/password should be/i,"La contraseña es demasiado corta o débil"],[/exceeded the maximum allowed size/i,"El archivo es demasiado grande"]];
const traducir = t => ERRORES.find(([r])=>r.test(t))?.[1] || t;
const ok = r => { if(r.error){ avisar(r.error.message); throw r.error; } return r.data; };
const nombre = p => p ? (p.display_name||p.username) : "Usuario eliminado";
const publica = ruta => db.storage.from("perfiles").getPublicUrl(ruta).data.publicUrl;
const ancha = () => matchMedia("(min-width:1000px)").matches;
const tactil = () => matchMedia("(pointer:coarse)").matches;

/* ---------- ventanas ---------- */
function dialogo(titulo,...nodos){
  $("#dlg").classList.remove("lateral","ajustes");
  $("#dlg").replaceChildren(el("form",{onsubmit:e=>e.preventDefault()},
    el("div",{className:"cabecera"},el("h2",{textContent:titulo}),botonIcono("cerrar","Cerrar",()=>$("#dlg").close())),...nodos));
  if(!$("#dlg").open) $("#dlg").showModal();
}
// Ventana de ajustes: secciones a un lado y contenido al otro. secciones: [nombre, icono, explicación, abrir]
function ventana(titulo,secciones,actual,nodos,{dentro="",pie=[]}={}){
  const d=$("#dlg"), s=secciones.find(x=>x[0]===actual), y=d.dataset.seccion===actual+dentro?d.querySelector(".hoja")?.scrollTop||0:0;
  dialogo("",el("nav",{className:"pestanas"},el("b",{className:"corto",textContent:titulo}),
      ...secciones.map(([n,ic,,ir])=>{ const b=boton("",ir,"sec"+(n===actual?" activo":"")); b.append(icono(ic),el("span",{textContent:n})); return b; }),el("span",{className:"hueco"}),...pie),
    el("section",{className:"hoja"},el("header",{},...(dentro?[botonIcono("izquierda","Volver",s[3])]:[]),el("div",{},el("h2",{textContent:dentro||actual}),...(dentro?[]:[el("small",{textContent:s[2]})])),botonIcono("cerrar","Cerrar",()=>d.close())),...nodos));
  d.querySelector(".cabecera").remove(); d.classList.add("ajustes"); d.dataset.seccion=actual+dentro; d.querySelector(".hoja").scrollTop=y; d.querySelector("nav .activo").scrollIntoView({block:"nearest",inline:"center"});
}
// Aviso breve que no interrumpe. Se vuelve a mostrar para quedar por encima de las ventanas
function avisar(t){
  t=traducir(t); const caja=$("#tostadas");
  if([...caja.children].some(x=>x.textContent===t)) return;
  const n=el("div",{textContent:t}); caja.append(n);
  try{ caja.hidePopover(); }catch{} try{ caja.showPopover(); }catch{}
  setTimeout(()=>{ n.remove(); if(!caja.children.length) try{ caja.hidePopover(); }catch{} },Math.max(4000,t.length*70));
}
function pedir(titulo,valor="",max=40){
  return new Promise(res=>{
    const i=el("input",{value:valor,maxLength:max}); i.setAttribute("aria-label",titulo);
    let dado=null;
    const listo=()=>{dado=i.value.trim()||null;$("#dlg").close()};
    i.onkeydown=e=>{if(e.key==="Enter"&&!e.isComposing){e.preventDefault();listo()}};
    $("#dlg").addEventListener("close",()=>res(dado),{once:true});
    dialogo(titulo,i,boton("Aceptar",listo,"")); i.focus(); i.select();
  });
}
function confirmar(titulo,texto,accion,fn){
  dialogo(titulo,el("p",{textContent:texto}),el("div",{className:"fila"},boton("Cancelar",()=>$("#dlg").close()),
    boton(accion,async()=>{ $("#dlg").close(); await fn(); },"peligro")));
}

/* ---------- perfiles ---------- */
function avatar(p,conEstado){
  const a=el("span",{className:"ava "+(p?.frame||"")});
  if(p?.avatar_path) a.style.backgroundImage=`url("${publica(p.avatar_path)}")`;
  else if(p?.id===BOT) a.style.backgroundImage='url("bot.png")';
  else { a.textContent=p?[...nombre(p)][0].toUpperCase():"?"; a.style.color=p?.color; }
  if(conEstado) a.append(el("i",{className:enLinea.get(p?.id)||""}));
  return a;
}
function portada(p){
  const d=el("div",{className:"portada"}); d.style.backgroundColor=p.banner_color; d.style.setProperty("--tono",p.color);
  if(p.banner_path) d.style.backgroundImage=`url("${publica(p.banner_path)}")`; else if(p.id===BOT) d.style.backgroundImage='url("bot-portada.png")';
  return d;
}
async function cargarPerfiles(ids,refrescar){
  const faltan=[...new Set(ids)].filter(i=>refrescar||!perfiles.has(i));
  if(faltan.length) ok(await db.from("profiles").select().in("id",faltan)).forEach(p=>perfiles.set(p.id,p));
}
const otro = x => x.requester===yo.id ? x.addressee : x.requester;
async function cargarAmistades(){
  if(!amistades || Date.now()-amistadesEn>60000){
    const f=ok(await db.from("friendships").select());
    await cargarPerfiles(f.map(otro),true);
    amistades=f; amistadesEn=Date.now();
  }
  return amistades;
}
const dmDe = u => [...indice.values()].find(c=>c.dm_a && (c.dm_a===u||c.dm_b===u));
async function abrirDM(u){
  let c=dmDe(u);
  if(!c){ const id=ok(await db.rpc("open_dm",{friend:u})); await cargarIndice(); c=indice.get(id)||{id}; }
  $("#dlg").close(); vista="amigos"; pintarRail(); await abrir(c.id,nombre(perfiles.get(u)));
}
async function solicitar(id){
  const r=await db.from("friendships").insert({requester:yo.id,addressee:id});
  if(r.error) return avisar(r.error.code==="23505"?"Ya existe una solicitud":r.error.message);
  amistades=null; avisar("Solicitud enviada"); pintarLista();
}
// Botones para hablar, añadir o quitar a alguien desde su ficha
async function accionesPerfil(id){
  const x=(await cargarAmistades()).find(f=>otro(f)===id);
  const bloqueo=!hayBloqueos?[]:[bloqueados.has(id)?boton("Desbloquear",async()=>{ ok(await db.from("blocks").delete().eq("blocked",id)); bloqueados.delete(id); $("#dlg").close(); repintar(); avisar("Desbloqueado. Para hablar en privado tenéis que volver a ser amigos"); })
    :boton("Bloquear",()=>confirmar("Bloquear a "+nombre(perfiles.get(id)),"Dejaréis de ser amigos, no podrá escribirte ni llamarte en privado y sus mensajes en los servidores saldrán ocultos.","Bloquear",async()=>{
      ok(await db.from("blocks").insert({blocked:id})); bloqueados.add(id); amistades=null; const c=indice.get(canal); if(c&&!c.server_id&&(c.dm_a===id||c.dm_b===id)) cerrarChat(); pintarLista(); repintar(); }))];
  if(bloqueados.has(id)) return bloqueo;
  if(!x) return [boton("Añadir amigo",()=>{ $("#dlg").close(); solicitar(id); },""),...bloqueo];
  if(!x.accepted) return [el("small",{textContent:"Solicitud de amistad pendiente"}),...bloqueo];
  return [el("div",{className:"fila"},boton("Enviar mensaje",()=>abrirDM(id),""),
    boton("Quitar amigo",()=>confirmar("Quitar amigo",`${nombre(perfiles.get(id))} dejará de estar en tu lista.`,"Quitar",async()=>{
      ok(await db.from("friendships").delete().eq("id",x.id)); amistades=null; const c=indice.get(canal); if(c&&!c.server_id&&(c.dm_a===id||c.dm_b===id)) cerrarChat(); pintarLista(); }))),...bloqueo];
}
async function verPerfil(id){
  if(id===yo.id) return editarPerfil();
  await cargarPerfiles([id],true);
  const p=perfiles.get(id); if(!p) return avisar("Esa cuenta ya no existe");
  const n=el("h3",{textContent:nombre(p)}); n.style.color=p.color;
  dialogo("Perfil",portada(p),avatar(p,true),el("div",{className:"ficha-perfil"},n,
    el("small",{textContent:`@${p.username} · ${ESTADOS[enLinea.get(id)]||"Desconectado"}`}),...(p.bio?[el("p",{textContent:p.bio})]:[])),...await accionesPerfil(id));
}
/* Elegir foto y encuadrarla. Se guarda ya pequeña: gasta poca memoria a todo el que la ve */
const MEDIDAS={avatar:[256,256],portada:[960,320],servidor:[256,256]};
function elegirFoto(tipo){
  return new Promise(res=>{
    const i=el("input",{type:"file",accept:"image/png,image/jpeg,image/gif,image/webp",oncancel:()=>res(null)});
    i.onchange=async()=>{
      const f=i.files[0]; if(!f) return res(null);
      if(!f.type.startsWith("image/") || f.size>25*1024*1024){ avisar("Elige una imagen de 25 MB como máximo"); return res(null); }
      if(f.type==="image/gif"){ if(f.size<=1024*1024) return res(f); avisar("Los GIF animados pueden ocupar hasta 1 MB. De este se usará solo la primera imagen"); }
      try{ res(await encuadrar(f,tipo)); }catch{ avisar("No se pudo leer esa imagen"); res(null); }
    };
    i.click();
  });
}
async function encuadrar(f,tipo){
  const [w,h]=MEDIDAS[tipo], img=await createImageBitmap(f), c=el("canvas",{width:w,height:h,className:tipo==="avatar"?"redondo":""}), g=c.getContext("2d");
  const base=Math.max(w/img.width,h/img.height); let zoom=1, x=img.width/2, y=img.height/2;
  const pintar=()=>{ const k=base*zoom, mw=w/k/2, mh=h/k/2; x=Math.min(img.width-mw,Math.max(mw,x)); y=Math.min(img.height-mh,Math.max(mh,y)); g.clearRect(0,0,w,h); g.imageSmoothingQuality="high"; g.drawImage(img,x-mw,y-mh,mw*2,mh*2,0,0,w,h); };
  const barra=el("input",{type:"range",min:1,max:4,step:.01,value:1,oninput:()=>{ zoom=+barra.value; pintar(); }}); barra.setAttribute("aria-label","Zoom");
  c.onpointerdown=e=>c.setPointerCapture(e.pointerId);
  c.onpointermove=e=>{ if(!c.hasPointerCapture(e.pointerId)) return; const k=base*zoom*c.clientWidth/w; x-=e.movementX/k; y-=e.movementY/k; pintar(); };
  c.onwheel=e=>{ e.preventDefault(); barra.value=zoom-Math.sign(e.deltaY)*.1; zoom=+barra.value; pintar(); };
  pintar();
  return new Promise(res=>{
    const d=$("#recorte"); let dado=null;
    d.replaceChildren(el("h2",{textContent:"Encuadra la imagen"}),c,el("label",{},"Zoom",barra),el("div",{className:"fila"},boton("Cancelar",()=>d.close()),
      boton("Usar imagen",()=>c.toBlob(b=>{ dado=b; d.close(); },"image/webp",.86),"")));
    d.addEventListener("close",()=>{ img.close(); d.replaceChildren(); res(dado); },{once:true}); d.showModal();
  });
}
async function subirImagen(f,tipo){
  if(!f) return null;
  if(!/^image\/(png|jpeg|gif|webp)$/.test(f.type) || f.size>3*1024*1024){ throw new Error("Imagen PNG, JPG, GIF o WEBP de 3 MB como máximo"); }
  const ruta=`${yo.id}/${tipo}-${Date.now()}.${f.type.split("/")[1]}`;
  const r=await db.storage.from("perfiles").upload(ruta,f,{contentType:f.type,cacheControl:"31536000"}); if(r.error) throw r.error;
  return ruta;
}
const MIOS=[["Mi perfil","cara","Así te ven los demás",()=>editarPerfil()],["Apariencia","paleta","Fondo, temas, colores y letra",()=>{ temaAparte=false; dialogoTema(); }],
  ["Voz y micrófono","micro","Qué micrófono usas y qué se oye de tu casa",()=>tel.dispositivos()],["Sonidos y avisos","campana","Cómo suena Respawn",()=>dialogoAvisos()]];
function mios(actual,...nodos){
  const salir=boton("",async()=>{await db.auth.signOut();location.reload()},"sec salir"); salir.append(icono("salir"),el("span",{textContent:"Cerrar sesión"}));
  ventana("Tus ajustes",MIOS,actual,nodos,{pie:[salir]});
}
let temaAparte=false;
function editarPerfil(){
  const campo=(t,n)=>el("label",{},t,n);
  const mote=el("input",{value:yo.display_name||"",maxLength:30,placeholder:yo.username});
  const bio=el("textarea",{value:yo.bio,maxLength:200,rows:3});
  const color=el("input",{type:"color",value:yo.color}), fondo=el("input",{type:"color",value:yo.banner_color});
  const opciones=(obj,sel)=>el("select",{},...Object.entries(obj).map(([v,t])=>el("option",{value:v,textContent:t,selected:v===sel})));
  const estado=opciones(ESTADOS,yo.status);
  const marco=opciones({ninguno:"Sin marco",neon:"Neón",fuego:"Fuego",arcoiris:"Arcoíris"},yo.frame);
  // Vista previa al momento
  const cara=avatar(yo), arriba=portada(yo), nuevas={}; // sin tocar: undefined; quitada: null
  const urls=[]; $("#dlg").addEventListener("close",()=>urls.forEach(u=>URL.revokeObjectURL(u)),{once:true});
  const poner=async(tipo,n)=>{ const f=await elegirFoto(tipo); if(!f) return; nuevas[tipo]=f; urls.push(URL.createObjectURL(f)); n.style.backgroundImage=`url("${urls.at(-1)}")`; if(n===cara) n.textContent=""; };
  const quitarla=(tipo,n)=>{ nuevas[tipo]=null; n.style.backgroundImage=""; if(n===cara){ n.textContent=[...nombre(yo)][0].toUpperCase(); n.style.color=color.value; } };
  for(const [n,tipo,t] of [[cara,"avatar","Cambiar foto de perfil"],[arriba,"portada","Cambiar portada"]]){ n.title=t; n.classList.add("cambiable"); n.onclick=()=>poner(tipo,n); }
  marco.onchange=()=>cara.className="ava cambiable "+marco.value; fondo.oninput=()=>arriba.style.backgroundColor=fondo.value;
  color.oninput=()=>cara.style.color=color.value;
  const guardar=boton("Guardar perfil",async()=>{
    guardar.disabled=true;
    try{
      const cambios={display_name:mote.value.trim(),bio:bio.value,color:color.value,banner_color:fondo.value,status:estado.value,frame:marco.value};
      const a=await subirImagen(nuevas.avatar,"avatar"), b=await subirImagen(nuevas.portada,"portada");
      if(nuevas.avatar!==undefined) cambios.avatar_path=a; if(nuevas.portada!==undefined) cambios.banner_path=b;
      const viejas=["avatar_path" in cambios&&yo.avatar_path,"banner_path" in cambios&&yo.banner_path].filter(Boolean);
      Object.assign(yo,ok(await db.from("profiles").update(cambios).eq("id",yo.id).select().single()));
      if(viejas.length) await db.storage.from("perfiles").remove(viejas);
      perfiles.set(yo.id,yo); anunciar(); $("#dlg").close(); pintarLista(); if(canal) repintar(); avisar("Perfil guardado");
    }catch(x){ avisar(x.message); guardar.disabled=false; }
  },"");
  mios("Mi perfil",arriba,cara,
    el("div",{className:"fila"},boton("Cambiar foto",()=>poner("avatar",cara),""),boton("Quitar foto",()=>quitarla("avatar",cara))),
    el("div",{className:"fila"},boton("Cambiar portada",()=>poner("portada",arriba)),boton("Quitar portada",()=>quitarla("portada",arriba))),
    campo("Nombre visible",mote),campo("Sobre ti",bio),campo("Estado",estado),
    campo("Marco",marco),
    el("div",{className:"fila"},campo("Color del nombre",color),campo("Color de portada",fondo)),
    guardar);
}

/* ---------- entrada ---------- */
let invitacion=codigoDe(location.search);
if(new URLSearchParams(location.search).has("invitacion")) history.replaceState(null,"",location.pathname);
$("#login").onsubmit = async e=>{
  e.preventDefault();
  const email=$("#email").value, password=$("#clave").value, b=$("#acceder"), decir=t=>{ $("#aviso").textContent=t; };
  decir(""); b.disabled=true;
  try{
    let r;
    if(!$("#campo-usuario").hidden){
      const username=$("#usuario").value.trim().toLowerCase();
      if(noIguales()) return decir("Las dos contraseñas no son iguales");
      if(TODOS.test(username)) return decir("Ese nombre está reservado");
      if(!/^[a-z0-9_]{3,20}$/.test(username)) return decir("Usuario: de 3 a 20 letras sin acentos, números o _");
      r = await db.auth.signUp({email,password,options:{data:{username}}});
      if(!r.error && !r.data.session) return decir("Revisa tu correo para confirmar la cuenta");
    } else r = await db.auth.signInWithPassword({email,password});
    if(r.error) return decir(traducir(r.error.message));
    await entrar();
  } finally { b.disabled=false; }
};
// El canal de voz se anuncia con una huella: solo lo reconoce quien ya conoce ese canal
async function huella(id){
  if(!huellas.has(id)){ const h=await crypto.subtle.digest("SHA-256",new TextEncoder().encode("voz:"+id)); huellas.set(id,[...new Uint8Array(h,0,12)].map(x=>x.toString(16).padStart(2,"0")).join("")); }
  return huellas.get(id);
}
const quienHabla = id => enVoz.get(huellas.get(id))||[];
async function anunciar(){
  if(!vivo) return; if(yo.status==="invisible") return avisador.decir(null);
  const c=tel.canal(), voz=c&&indice.get(c)?.server_id?await huella(c):null; avisador.decir({estado:yo.status,voz});
}

async function entrar(){
  const {data:{session}} = await db.auth.getSession();
  if(!session){ $("#login").hidden=false; if(invitacion) $("#aviso").textContent="Entra o crea tu cuenta para aceptar la invitación"; return; }
  yo = ok(await db.from("profiles").select().eq("id",session.user.id).single());
  perfiles.set(yo.id,yo);
  $("#login").hidden=true; $("#app").hidden=false; $("#app").classList.add("abierto");
  if(yo.status===undefined) avisar("Falta ejecutar mejoras.sql en Supabase (SQL Editor).");
  for(const [id,x] of guardado.leer("sinleer:"+yo.id,[])) sinLeer.set(id,x);
  visto=guardado.leer("visto:"+yo.id,0);
  srv=Servidores({db,ok,invitar,dialogo,ventana,pedir,avisar,confirmar,avatar,nombre,perfiles,cargarPerfiles,publica,subirImagen,esAmigo:async u=>(await cargarAmistades()).some(f=>f.accepted&&otro(f)===u),elegirFoto,portada,verPerfil,accionesPerfil,cerrarChat,pintarRail,enLinea,resumirMensaje,quienHabla,entrarVoz:async id=>{ await irA(id); tel.unirse(id); },
    yo:()=>yo, canal:()=>canal, refrescar, irAAmigos:()=>{vista="amigos";cerrarChat();pintarRail();pintarLista()}});
  tel=Llamadas({ db,ok,avisar,dialogo,mios,nombre,perfiles,avatar,portada,cargarPerfiles,irA,tituloDe,anunciar,yo:()=>yo,canal:()=>canal,indice:()=>indice,
    silenciado:id=>silenciados.has(id),mostrar:m=>{ if(m.channel_id===canal){ const f=alFinal(); pintarMensaje(m); if(f) abajo(); } }});
  if(window.Notification?.permission==="default") addEventListener("click",()=>Notification.requestPermission(),{once:true});
  cerrarChat();
  await Promise.all([cargarIndice(),
    db.from("reactions").select("id").limit(1).then(r=>{ hayReacciones=!r.error; }),
    db.from("blocks").select("blocked").then(r=>{ hayBloqueos=!r.error; for(const x of r.data||[]) bloqueados.add(x.blocked); })]);
  await ponerAlDia();
  enVivo();
  const cambios=db.channel("servidores");
  for(const table of ["channels","categories","members","roles","member_roles","channel_roles"])
    cambios.on("postgres_changes",{event:"*",schema:"public",table},refrescar);
  cambios.subscribe();
  if(hayReacciones) db.channel("reacciones")
    .on("postgres_changes",{event:"INSERT",schema:"public",table:"reactions"},p=>{ if(mensajes.has(p.new.message_id)) cargarPerfiles([p.new.user_id]).then(()=>{ apuntar(p.new); pintarReacciones(p.new.message_id); }); })
    .on("postgres_changes",{event:"DELETE",schema:"public",table:"reactions"},p=>{ for(const [m,x] of reacciones) if(x.delete(p.old.id)) return pintarReacciones(m); }).subscribe();
  pintarRail();
  const ultimo=guardado.leer("ultimo:"+yo.id,null);
  if(ultimo && indice.has(ultimo) && ancha()) irA(ultimo); else pintarLista();
  verInvitacion();
}
function enVivo(){
  const ch=vivo=db.channel("vivo",{config:{presence:{key:yo.id}}}); avisador=anunciador(ch);
  vivo.on("presence",{event:"sync"},()=>{
      enLinea.clear(); enVoz.clear(); enLinea.set(BOT,"online");
      for(const [id,x] of Object.entries(vivo.presenceState())){
        enLinea.set(id,x.at(-1).estado);
        for(const v of new Set(x.map(y=>y.voz).filter(Boolean))) enVoz.set(v,[...(enVoz.get(v)||[]),id]);
      }
      const h=JSON.stringify([...enVoz]), cambia=h!==huellaVoz; huellaVoz=h;
      if(vista==="amigos" || cambia) pintarLista(); srv.pintarMiembros();
    })
    .on("postgres_changes",{event:"INSERT",schema:"public",table:"messages"},p=>llega(p.new))
    .on("postgres_changes",{event:"UPDATE",schema:"public",table:"messages"},p=>{ tel.mensajeCambiado(p.new); if(mensajes.has(p.new.id)) pintarMensaje(p.new); })
    .on("postgres_changes",{event:"DELETE",schema:"public",table:"messages"},p=>quitar(p.old.id))
    .on("postgres_changes",{event:"*",schema:"public",table:"friendships"},()=>{ amistades=null; pintarLista(); })
    .subscribe(s=>{
      if(vivo!==ch) return;
      if(s==="SUBSCRIBED"){ caidas=0; avisador.otra(); anunciar(); $("#conexion").hidden=true; if(conectado) recuperar(); conectado=true; return; }
      if(conectado) $("#conexion").hidden=false;
      if(s==="CLOSED"){ vivo=null; avisador.parar(); db.removeChannel(ch); setTimeout(enVivo,espera(caidas++)); } // supabase-js no vuelve solo si le cierran la sala
    });
}
addEventListener("offline",()=>{ if(yo) $("#conexion").hidden=false; });
addEventListener("online",()=>{ if(yo){ $("#conexion").hidden=true; recuperar(); } });

async function cargarIndice(){
  const [s,c]=await Promise.all([db.from("servers").select().order("name"),db.from("channels").select()]);
  servidores=ok(s); indice=new Map(ok(c).map(x=>[x.id,x]));
  await Promise.all([...indice.values()].filter(x=>x.server_id).map(x=>huella(x.id)));
}
// Vuelve a leer permisos, canales y miembros cuando algo cambia
function refrescar(){
  clearTimeout(refresco);
  refresco=setTimeout(async()=>{
    srv.olvidar(); await cargarIndice(); tel.revisar(); pintarRail(); pintarLista();
    const id=canal; if(!id) return;
    if(!indice.has(id)) return cerrarChat();
    if(indice.get(id).server_id) $("#titulo").textContent=tituloDe(id);
    await srv.alAbrir(id); if(id===canal) repintar();
  },300);
}
const tituloDe = id => { const c=indice.get(id); return !c ? "Chat" : c.server_id ? sinVoz(c.name) : nombre(perfiles.get(c.dm_a===yo.id?c.dm_b:c.dm_a)); };
async function irA(id){
  let c=indice.get(id); if(!c){ await cargarIndice(); c=indice.get(id); } if(!c) return avisar("Ese chat ya no está disponible");
  if(!c.server_id) await cargarPerfiles([c.dm_a,c.dm_b]);
  vista=servidores.find(s=>s.id===c.server_id)||"amigos"; pintarRail(); await abrir(id,tituloDe(id));
}

/* ---------- sin leer y avisos ---------- */
const TODOS = /^(todos|everyone)$/, meNombra = m => !!m.everyone || new RegExp(`(^|[^a-z0-9_.@])@${yo.username}(?![a-z0-9_])`,"i").test(partir(m.content).texto);
function guardarLeidos(){ guardado.poner("visto:"+yo.id,visto); guardado.poner("sinleer:"+yo.id,[...sinLeer]); pintarGlobos(); }
function contar(m){
  visto=Math.max(visto,m.id);
  if(m.user_id===yo.id || bloqueados.has(m.user_id)) return false;
  const x=sinLeer.get(m.channel_id)||{n:0,yo:0};
  sinLeer.set(m.channel_id,{n:x.n+1,yo:x.yo+(meNombra(m)?1:0)}); return true;
}
function marcarLeido(id){ if(sinLeer.delete(id)) guardarLeidos(); }
// Lo que llegó con la app cerrada o sin conexión
async function ponerAlDia(){
  if(!visto){ visto=ok(await db.from("messages").select("id").order("id",{ascending:false}).limit(1))[0]?.id||0; return guardarLeidos(); }
  const nuevos=ok(await db.from("messages").select().gt("id",visto).order("id",{ascending:false}).limit(500)).reverse();
  for(const m of nuevos) if(m.channel_id!==canal || document.hidden) contar(m); else visto=Math.max(visto,m.id);
  guardarLeidos();
}
async function recuperar(){
  await ponerAlDia();
  const id=canal; if(!id) return;
  const m=ok(await db.from("messages").select().eq("channel_id",id).order("id",{ascending:false}).limit(PAGINA)).reverse();
  await cargarPerfiles(m.map(x=>x.user_id)); if(canal!==id) return;
  const pegado=alFinal(), vivos=new Set(m.map(x=>x.id));
  // Lo que falta dentro del tramo leído se borró mientras no había conexión
  if(m.length) for(const k of [...mensajes.keys()]) if(k>=m[0].id && !vivos.has(k)) quitar(k);
  // Un hueco de más de una página obliga a empezar de cero para no dejar saltos
  if(m.length===PAGINA && mensajes.size && !m.some(x=>mensajes.has(x.id))){ mensajes.clear(); adjuntos.clear(); $("#mensajes").replaceChildren(); hayMas=true; }
  m.forEach(x=>pintarMensaje(x)); cargarReacciones(m.map(x=>x.id)); if(pegado) abajo();
}
function globo(id){
  const x=sinLeer.get(id); if(!x) return null;
  if(silenciados.has(id) && !x.yo) return null;
  return el("span",{className:"globo"+(x.yo||!indice.get(id)?.server_id?" fuerte":""),textContent:x.n>99?"99+":x.n});
}
function pintarGlobos(){
  let total=0; const porServidor=new Map();
  for(const [id,x] of sinLeer){
    if(silenciados.has(id) && !x.yo) continue;
    const s=indice.get(id)?.server_id||"amigos", y=porServidor.get(s)||{n:0,f:false};
    porServidor.set(s,{n:y.n+x.n,f:y.f||x.yo>0||s==="amigos"}); total+=x.n;
  }
  document.title=(total?`(${total>99?"99+":total}) `:"")+"Respawn";
  for(const b of document.querySelectorAll("#rail [data-id]")){
    b.querySelector(".globo")?.remove(); const x=porServidor.get(b.dataset.id);
    if(x) b.append(el("span",{className:"globo"+(x.f?" fuerte":""),textContent:x.n>99?"99+":x.n}));
  }
  for(const b of document.querySelectorAll("#lista [data-canal]")){
    b.querySelector(".globo")?.remove(); const g=globo(b.dataset.canal); if(g) b.append(g);
    b.classList.toggle("nuevo",!!g); b.classList.toggle("mudo",silenciados.has(b.dataset.canal));
  }
}
function pitido(m){ if(yo.status!=="ocupado") Sonidos.tocar(meNombra(m)||!indice.get(m.channel_id)?.server_id?"mencion":"mensaje"); }
async function notificar(m){
  if(window.Notification?.permission!=="granted" || yo.status==="ocupado") return;
  const c=indice.get(m.channel_id), de=nombre(perfiles.get(m.user_id));
  const titulo=c?.server_id?`${de} en #${sinVoz(c.name)}`:de, op={body:m.content===LLAMANDO?"📞 Te está llamando":resumen(m),tag:m.channel_id,icon:"icono192.png",data:{canal:m.channel_id},...(m.content===LLAMANDO?{requireInteraction:true,renotify:true,vibrate:[400,200,400,200,400]}:{})};
  try{ const n=new Notification(titulo,op); n.onclick=()=>{ window.focus(); n.close(); irA(m.channel_id); }; }
  catch{ (await navigator.serviceWorker?.getRegistration())?.showNotification(titulo,op); } // en Android solo funciona así
}
navigator.serviceWorker?.addEventListener("message",e=>{ if(e.data?.canal && yo) irA(e.data.canal); });
async function llega(m){
  if(m.id<=visto && mensajes.has(m.id)) return;
  await cargarPerfiles([m.user_id]);
  const abierto=m.channel_id===canal, leyendo=abierto && !document.hidden;
  if(!indice.has(m.channel_id)) await cargarIndice();
  tel.mensajeNuevo(m); leerVoz(m);
  if(abierto && canal===m.channel_id){
    const pegado=alFinal(); pintarMensaje(m);
    if(!leyendo && m.user_id!==yo.id && !$("#mensajes .corte")) document.getElementById("m"+m.id)?.classList.add("corte");
    if(pegado) abajo(); else if(m.user_id!==yo.id) $("#bajar").classList.add("hay");
    dejarDeEscribir(nombre(perfiles.get(m.user_id)));
  }
  if(leyendo){ visto=Math.max(visto,m.id); return guardarLeidos(); }
  const ajeno=contar(m); guardarLeidos();
  if(!ajeno || (silenciados.has(m.channel_id) && !meNombra(m))) return;
  if(![LLAMANDO,RECHAZADA].includes(m.content)) pitido(m); if(document.hidden || (m.content===LLAMANDO && !document.hasFocus())) notificar(m);
}
document.addEventListener("visibilitychange",()=>{ if(!document.hidden && canal) marcarLeido(canal); });
function dialogoAvisos(){
  const linea=(t,v,fn)=>interruptor(t,"",v,fn);
  mios("Sonidos y avisos",
    linea("Sonidos de mensajes",guardado.leer("sonido",true),e=>{ guardado.poner("sonido",e.target.checked); if(e.target.checked) Sonidos.tocar("mensaje"); }),
    linea("Sonidos de llamadas",guardado.leer("sonidoLlamadas",true),e=>{ guardado.poner("sonidoLlamadas",e.target.checked); if(e.target.checked) Sonidos.tocar("entra"); }),
    el("label",{},"Estilo",el("select",{onchange:e=>{ Sonidos.cambiar({estilo:e.target.value}); Sonidos.tocar("mencion",true); }},...Object.entries(ESTILOS).map(([v,t])=>el("option",{value:v,textContent:t,selected:v===Sonidos.ajustes().estilo})))),
    el("label",{},"Volumen",el("input",{type:"range",min:0,max:100,value:Sonidos.ajustes().volumen,onchange:e=>{ Sonidos.cambiar({volumen:+e.target.value}); Sonidos.tocar("mensaje",true); }})),
    el("small",{textContent:"Pulsa para escuchar cada uno:"}),
    el("div",{className:"fila probar"},...[["mensaje","Mensaje"],["mencion","Mención"],["entrante","Te llaman"],["saliente","Llamando"]].map(([n,t])=>boton(t,()=>Sonidos.tocar(n,true)))),
    linea("Notificaciones del sistema",window.Notification?.permission==="granted",async e=>{
      const p=await window.Notification?.requestPermission(); e.target.checked=p==="granted";
      avisar(p==="granted"?"Notificaciones activadas mientras la app esté abierta. Para quitarlas, usa los permisos del navegador":"Este navegador no permite las notificaciones");
    }),
    el("small",{textContent:"En estado «Ocupado» no suena ni avisa nada. Con la campana de arriba silencias un solo chat: ahí solo te avisarán si te mencionan."}));
}
$("#silenciar").onclick=()=>{
  if(!canal) return; silenciados.has(canal)?silenciados.delete(canal):silenciados.add(canal);
  guardado.poner("silenciados",[...silenciados]); pintarSilencio(); pintarGlobos();
};
function pintarSilencio(){
  const s=silenciados.has(canal), t=s?"Activar avisos de este chat":"Silenciar este chat", b=$("#silenciar");
  b.replaceChildren(icono(s?"silencio":"campana")); b.title=t; b.setAttribute("aria-label",t);
}

/* ---------- barras laterales ---------- */
function pintarRail(){
  const lado=(ic,t,fn,cls="")=>botonIcono(ic,t,fn,cls);
  const amigos=lado("amigos","Amigos",()=>{vista="amigos";pintarRail();pintarLista()},vista==="amigos"?"activo":""); amigos.dataset.id="amigos";
  $("#rail").replaceChildren(amigos,el("hr"),
    ...servidores.map(s=>{
      const foto=srv.icono(s), b=boton(foto?"":s.name.slice(0,2).toUpperCase(),()=>{vista=s;pintarRail();pintarLista()},vista.id===s.id?"activo":"");
      if(foto) b.style.background=`url("${foto}") center/cover`;
      b.title=s.name; b.setAttribute("aria-label",s.name); b.dataset.id=s.id; return b;}),
    lado("mas","Crear o unirse a un servidor",dialogoServidor), el("span",{className:"hueco"}),
    lado("buscar","Ir a un chat (Ctrl+K)",saltador), lado("paleta","Personalizar: fondo y temas",()=>{ temaAparte=true; dialogoTema(); }), lado("campana","Sonidos y avisos",dialogoAvisos));
  pintarGlobos();
}
async function pintarLista(){
  const actual=vista, mio=++turno, nodos=[];
  const elegir=(id,titulo,cls,...hijos)=>{
    const b=el("button",{type:"button",className:cls+(canal===id?" activo":""),onclick:()=>abrir(id,titulo)},...hijos);
    b.dataset.canal=id; return b;
  };
  if(actual==="amigos"){
    const f=await cargarAmistades();
    nodos.push(el("div",{className:"cabecera"},el("h2",{textContent:"Amigos"}),botonIcono("mas","Añadir amigo",anadirAmigo)));
    const recibidas=f.filter(x=>!x.accepted&&x.addressee===yo.id), enviadas=f.filter(x=>!x.accepted&&x.requester===yo.id);
    if(recibidas.length) nodos.push(el("h3",{textContent:`Solicitudes — ${recibidas.length}`}));
    for(const x of recibidas) nodos.push(el("div",{className:"fila solicitud"},avatar(perfiles.get(otro(x))),el("span",{textContent:nombre(perfiles.get(otro(x)))}),
      botonIcono("si","Aceptar", async()=>{ok(await db.from("friendships").update({accepted:true}).eq("id",x.id));amistades=null;pintarLista()}),
      botonIcono("cerrar","Rechazar", async()=>{ok(await db.from("friendships").delete().eq("id",x.id));amistades=null;pintarLista()})));
    const amigos=f.filter(x=>x.accepted).map(x=>perfiles.get(otro(x))).filter(Boolean).sort((a,b)=>nombre(a).localeCompare(nombre(b)));
    if(!canal && mio===turno) pintarInicio(amigos); pintarEmblema();
    for(const [t,g] of [["En línea",amigos.filter(p=>enLinea.has(p.id))],["Desconectados",amigos.filter(p=>!enLinea.has(p.id))]]){
      if(g.length) nodos.push(el("h3",{textContent:`${t} — ${g.length}`}));
      for(const p of g){
        const n=el("span",{className:"corto",textContent:nombre(p)}), dm=dmDe(p.id)?.id; n.style.color=p.color;
        const b=el("button",{type:"button",className:"sec persona"+(dm&&dm===canal?" activo":"")+(enLinea.has(p.id)?"":" fuera"),title:p.bio||nombre(p),onclick:()=>abrirDM(p.id)},avatar(p,true),n);
        if(dm) b.dataset.canal=dm;
        b.firstChild.onclick=e=>{e.stopPropagation();verPerfil(p.id)};
        nodos.push(b);
      }
    }
    if(!amigos.length) nodos.push(el("p",{className:"nota",textContent:"Aún no tienes amigos aquí. Añade a alguien por su nombre de usuario."}));
    for(const x of enviadas) nodos.push(el("div",{className:"fila nota"},el("span",{textContent:"Esperando a "+nombre(perfiles.get(otro(x)))}),
      botonIcono("cerrar","Cancelar solicitud",async()=>{ok(await db.from("friendships").delete().eq("id",x.id));amistades=null;pintarLista()})));
  } else {
    const s=await srv.lista(actual.id,elegir);
    if(!s){ if(actual===vista && navigator.onLine){ vista="amigos"; cerrarChat(); await cargarIndice(); pintarRail(); pintarLista(); } return; }
    nodos.push(...s);
  }
  if(mio!==turno) return;
  const n=el("b",{textContent:nombre(yo)}); n.style.color=yo.color;
  const mia=el("button",{type:"button",className:"yo",onclick:editarPerfil,title:"Editar perfil"},avatar(yo),el("span",{},n,el("small",{textContent:ESTADOS[yo.status]||"Perfil"})),icono("ajustes"));
  const caja=$("#lista"), y=caja.querySelector(".rollo")?.scrollTop||0, rollo=el("div",{className:"rollo"},...nodos);
  caja.replaceChildren(rollo,tel.barra,mia); rollo.scrollTop=y; pintarGlobos();
}
async function anadirAmigo(){
  const n=(await pedir("Usuario de tu amigo","",21))?.toLowerCase().replace(/^@/,""); if(!n) return;
  const p=ok(await db.from("profiles").select().eq("username",n).maybeSingle());
  if(!p || p.id===yo.id) return avisar("No hay nadie con ese nombre de usuario");
  perfiles.set(p.id,p); solicitar(p.id);
}
function dialogoServidor(){
  dialogo("Servidores",
    boton("Crear servidor",async()=>{const n=await pedir("Nombre del servidor"); if(n) irAServidor(ok(await db.rpc("create_server",{n})))},""),
    boton("Unirme con un enlace",async()=>{const c=await pedir("Pega el enlace de invitación","",200); if(c) unirse(c)}));
}
async function irAServidor(id){ await cargarIndice(); vista=servidores.find(s=>s.id===id)||vista; pintarRail(); pintarLista(); $("#app").classList.add("abierto"); }
function codigoDe(t){ return /^(?:.*[?&]invitacion=|respawn:\/*)?([A-Za-z0-9_-]{4,64})\/?(?:[&#].*)?$/.exec(t.trim())?.[1]; }
async function unirse(t){
  const code=codigoDe(t); if(!code) return avisar("Ese enlace de invitación no es válido");
  try{ const id=ok(await db.rpc("join_server",{code})); $("#dlg").close(); await irAServidor(id); }catch(x){ avisar(x.message); }
}
async function invitar(s){
  const {data,error}=await db.rpc("create_invite",{s:s.id}), enlace=location.origin+location.pathname+"?invitacion="+(error?s.invite:data);
  if(error && !/create_invite/.test(error.message)) return avisar(error.message);
  const i=el("input",{value:enlace,readOnly:true,onclick:e=>e.target.select()}); i.setAttribute("aria-label","Enlace de invitación");
  const copiar=async()=>{ try{ await navigator.clipboard.writeText(enlace); avisar("Enlace copiado"); }catch{ i.select(); } };
  dialogo("Invitar a "+s.name,i,boton("Copiar enlace",copiar,""),el("small",{textContent:error?"No caduca.":"Caduca en 7 días."})); copiar();
}
async function verInvitacion(){
  const code=invitacion; if(!code) return; invitacion=null;
  const {data,error}=await db.rpc("invite_info",{c:code}), s=data?.[0];
  if(!error && !s) return avisar("Esta invitación no es válida o ha caducado");
  dialogo("Te han invitado a "+(s?.name||"un servidor"),
    ...(s?[el("p",{textContent:s.description||""}),el("small",{textContent:s.members+(s.members===1?" miembro":" miembros")})]:[]),
    boton("Entrar en el servidor",()=>unirse(code),""),
    ...(/Windows|Android/.test(navigator.userAgent)&&!/Electron/.test(navigator.userAgent)?[boton("Abrir en la aplicación",()=>{ location.href="respawn://"+code; })]:[]));
}
// Ctrl+K: ir a cualquier chat escribiendo parte del nombre
async function saltador(){
  const f=await cargarAmistades(), sitios=[];
  for(const x of f) if(x.accepted){ const p=perfiles.get(otro(x)); if(p) sitios.push({t:nombre(p),s:"@"+p.username,ic:"amigos",ir:()=>abrirDM(p.id),id:dmDe(p.id)?.id}); }
  for(const c of indice.values()) if(c.server_id) sitios.push({t:sinVoz(c.name),s:servidores.find(s=>s.id===c.server_id)?.name||"",ic:esVoz(c)?"voz":"almohadilla",id:c.id,ir:()=>{ $("#dlg").close(); irA(c.id); }});
  sitios.sort((a,b)=>(sinLeer.has(b.id)-sinLeer.has(a.id))||a.t.localeCompare(b.t));
  const i=el("input",{placeholder:"Amigo, canal o servidor"}), lista=el("div",{className:"resultados"}); let vistos=[], n=0;
  i.setAttribute("aria-label","Buscar chat");
  const pintar=()=>{
    const q=llano(i.value.trim()); vistos=sitios.filter(x=>llano(x.t+" "+x.s).includes(q)).slice(0,30); n=Math.min(n,Math.max(0,vistos.length-1));
    lista.replaceChildren(...vistos.map((x,k)=>el("button",{type:"button",className:"sec opcion"+(k===n?" activo":""),onclick:x.ir},icono(x.ic),el("span",{className:"corto",textContent:x.t}),el("small",{textContent:x.s}))));
    if(!vistos.length) lista.append(el("p",{textContent:"Nada coincide."}));
    lista.children[n]?.scrollIntoView({block:"nearest"});
  };
  i.oninput=()=>{n=0;pintar()};
  i.onkeydown=e=>{
    if(e.key==="ArrowDown"||e.key==="ArrowUp"){ e.preventDefault(); n=(n+(e.key==="ArrowDown"?1:-1)+vistos.length)%(vistos.length||1); pintar(); }
    if(e.key==="Enter"){ e.preventDefault(); vistos[n]?.ir(); }
  };
  pintar(); dialogo("Ir a…",i,lista); i.focus();
}

/* ---------- reacciones ---------- */
let reaccionando=null; // mensaje al que se añade la reacción desde el selector de emojis
function apuntar(r){ if(!reacciones.has(r.message_id)) reacciones.set(r.message_id,new Map()); reacciones.get(r.message_id).set(r.id,{emoji:r.emoji,u:r.user_id}); }
async function cargarReacciones(ids){
  if(!hayReacciones || !ids.length) return; const id=canal, tandas=[];
  for(let i=0;i<ids.length;i+=150) tandas.push(db.from("reactions").select("id,message_id,user_id,emoji").in("message_id",ids.slice(i,i+150)));
  const todas=(await Promise.all(tandas)).flatMap(r=>r.data||[]); await cargarPerfiles(todas.map(r=>r.user_id)); if(canal!==id) return;
  ids.forEach(i=>reacciones.delete(i)); todas.forEach(apuntar); const pegado=alFinal(); ids.forEach(pintarReacciones); if(pegado) hilo.scrollTop=hilo.scrollHeight;
}
function filaReacciones(id){
  const grupos=new Map(); for(const x of reacciones.get(id)?.values()||[]) grupos.set(x.emoji,[...(grupos.get(x.emoji)||[]),x.u]);
  if(!grupos.size) return null;
  return el("div",{className:"reacciones"},...[...grupos].map(([e,us])=>{
    const b=el("button",{type:"button",className:"reaccion"+(us.includes(yo.id)?" mia":""),title:us.slice(0,12).map(u=>nombre(perfiles.get(u))).join(", ")+(us.length>12?` y ${us.length-12} más`:""),onclick:()=>reaccionar(id,e)},e,el("b",{textContent:us.length}));
    b.setAttribute("aria-pressed",us.includes(yo.id)); return b; }),botonIcono("reaccion","Añadir reacción",()=>elegirReaccion(id),"reaccion"));
}
function pintarReacciones(id){
  const c=document.querySelector(`#m${id} .cuerpo`); if(!c) return; const pegado=alFinal();
  c.querySelector(".reacciones")?.remove(); const f=filaReacciones(id); if(f) c.append(f); if(pegado) hilo.scrollTop=hilo.scrollHeight;
}
async function reaccionar(id,emoji){
  const mia=[...(reacciones.get(id)||[])].find(([,x])=>x.u===yo.id&&x.emoji===emoji);
  if(mia){ const r=await db.from("reactions").delete().eq("id",mia[0]); if(r.error) return avisar(r.error.message); reacciones.get(id)?.delete(mia[0]); return pintarReacciones(id); }
  const m=mensajes.get(id); if(!m) return;
  const r=await db.from("reactions").insert({message_id:id,channel_id:m.channel_id,emoji}).select("id,message_id,user_id,emoji").single();
  if(r.error){ if(r.error.code!=="23505") avisar(/row-level/.test(r.error.message)?"Puedes poner hasta 10 reacciones en cada mensaje":r.error.message); return; }
  if(mensajes.has(id)){ apuntar(r.data); pintarReacciones(id); }
}
function elegirReaccion(id){ reaccionando=id; $("#emojis").hidden=false; filtro.value=""; pintarEmojis(); if(!tactil()) filtro.focus(); }

/* ---------- chat ---------- */
const hilo=$("#hilo");
const alFinal = () => hilo.scrollHeight-hilo.scrollTop-hilo.clientHeight<90;
// Solo se conservan en memoria los mensajes recientes; al subir se vuelven a pedir
const TOPE=250;
function aligerar(){
  if(mensajes.size<=TOPE || cargando) return; const ol=$("#mensajes");
  while(ol.children.length>TOPE-50){ const id=+ol.firstElementChild.id.slice(1); mensajes.delete(id); adjuntos.delete(id); reacciones.delete(id); ol.firstElementChild.remove(); }
  hayMas=true; principio(); if(ol.firstElementChild) agrupar(ol.firstElementChild);
}
const abajo = () => { aligerar(); hilo.scrollTop=hilo.scrollHeight; $("#bajar").hidden=true; $("#bajar").classList.remove("hay"); };
$("#bajar").append(icono("abajo"),"Ir a lo último");
$("#bajar").onclick=abajo;
hilo.onscroll=()=>{
  const f=alFinal(); $("#bajar").hidden=f; if(f) $("#bajar").classList.remove("hay");
  if(hilo.scrollTop<250) cargarMas();
};
function guardarBorrador(id){
  const texto=$("#texto").value;
  if(texto||pendientes.length||respuesta) borradores.set(id,{texto,pendientes,respuesta}); else borradores.delete(id);
}
function cerrarChat(){
  if(canal) guardarBorrador(canal);
  canal=null; srv?.cerrar(); mensajes.clear(); adjuntos.clear(); citados.clear(); reacciones.clear(); destapados.clear(); reaccionando=null; hayMas=false; cargando=false;
  $("#mensajes").replaceChildren(); $("#susurro")?.remove(); $("#titulo").textContent="Respawn"; $("#texto").value=""; $("#texto").disabled=true;
  pendientes=[]; pintarPendientes(); responder(null); cerrarSugerencias(); $("#emojis").hidden=true;
  if(sala) db.removeChannel(sala); sala=null; escribiendo.forEach(clearTimeout); escribiendo.clear(); pintarEscribiendo();
  $("#emblema").replaceChildren(); $("main").classList.remove("teatro"); hilo.hidden=true; $("#pie").hidden=true; $("#bajar").hidden=true; $("#inicio").hidden=true; $("#buscar").hidden=true; $("#silenciar").hidden=true; $("#vacio").hidden=false; tel?.pintar();
}
// Pantalla de inicio: a quién puedes hablar ahora mismo
function pintarInicio(amigos){
  const h=new Date().getHours(), conectados=amigos.filter(p=>enLinea.has(p.id)), otros=amigos.filter(p=>!enLinea.has(p.id));
  const tarjeta=p=>{
    const c=el("article",{className:"amigo"+(enLinea.has(p.id)?"":" fuera")},portada(p),avatar(p,true),el("b",{className:"corto",textContent:nombre(p)}),
      el("small",{className:"corto",textContent:enLinea.has(p.id)?ESTADOS[enLinea.get(p.id)]||"En línea":"Desconectado"}),
      el("div",{className:"fila"},botonIcono("chat","Escribir a "+nombre(p),()=>abrirDM(p.id),"sec"),botonIcono("telefono","Llamar a "+nombre(p),async()=>{ await abrirDM(p.id); const d=dmDe(p.id)?.id; if(d) tel.unirse(d); },"")));
    c.querySelector(".ava").onclick=()=>verPerfil(p.id); return c;
  };
  $("#vacio").replaceChildren(el("div",{className:"saludo"},el("h2",{textContent:`${h<6||h>20?"Buenas noches":h<14?"Buenos días":"Buenas tardes"}, ${nombre(yo)}`}),
      el("p",{textContent:conectados.length?conectados.length===1?`${nombre(conectados[0])} está en línea.`:`${conectados.length} amigos están en línea.`:amigos.length?"Ahora mismo no hay nadie en línea.":"Añade a tus amigos para empezar a hablar."})),
    el("div",{className:"amigos"},...[...conectados,...otros].slice(0,12).map(tarjeta)),
    el("div",{className:"fila atajos"},boton("Añadir amigo",anadirAmigo,amigos.length?"sec":""),boton("Crear o unirse a un servidor",dialogoServidor),boton("Ir a un chat · Ctrl+K",saltador)));
}
function pintarEscribiendo(){
  const q=[...escribiendo.keys()];
  $("#escribiendo").textContent=!q.length?"":q.length===1?q[0]+" está escribiendo…":q.length<4?q.slice(0,-1).join(", ")+" y "+q.at(-1)+" están escribiendo…":"Varias personas están escribiendo…";
}
function dejarDeEscribir(n){ clearTimeout(escribiendo.get(n)); if(escribiendo.delete(n)) pintarEscribiendo(); }
async function abrir(id,titulo){
  $("#app").classList.remove("abierto");
  if(canal===id) return;
  cerrarChat(); canal=id;
  sala=db.channel("sala:"+id).on("broadcast",{event:"escribe"},({payload})=>{
    const n=String(payload?.n||"").slice(0,30); if(!n) return;
    clearTimeout(escribiendo.get(n)); escribiendo.set(n,setTimeout(()=>dejarDeEscribir(n),3000)); pintarEscribiendo();
  }).subscribe();
  const nuevos=sinLeer.get(id)?.n||0, b=borradores.get(id);
  $("#titulo").textContent=titulo; pintarEmblema(); $("#vacio").hidden=true; hilo.hidden=false; $("#pie").hidden=false; $("#buscar").hidden=false; $("#silenciar").hidden=false;
  if(b){ $("#texto").value=b.texto; pendientes=b.pendientes; pintarPendientes(); if(b.respuesta) responder(b.respuesta); }
  cargarOrdenes(id); crecer(); pintarSilencio(); tel.pintar(); guardado.poner("ultimo:"+yo.id,id);
  $("#mensajes").replaceChildren(...Array.from({length:6},()=>el("li",{className:"esqueleto"})));
  pintarLista();
  let m;
  try{
    [,m]=await Promise.all([srv.alAbrir(id),
      db.from("messages").select().eq("channel_id",id).order("id",{ascending:false}).limit(PAGINA).then(ok)]);
    await cargarPerfiles(m.map(x=>x.user_id));
  }catch{ if(canal===id) $("#mensajes").replaceChildren(el("li",{className:"nota",textContent:"No se pudieron cargar los mensajes. Cambia de chat y vuelve a intentarlo."})); return; }
  if(canal!==id) return;
  document.querySelectorAll(".esqueleto").forEach(x=>x.remove());
  hayMas=m.length===PAGINA; m.reverse().forEach(x=>pintarMensaje(x)); principio(); cargarReacciones(m.map(x=>x.id));
  marcarLeido(id); abajo();
  // Separador en el primer mensaje sin leer
  let quedan=nuevos, primero=null;
  for(const x of [...mensajes.values()].sort((a,b)=>b.id-a.id)){ if(!quedan) break; if(x.user_id!==yo.id){ quedan--; primero=x.id; } }
  if(primero){ const li=document.getElementById("m"+primero); li.classList.add("corte"); if(li.offsetTop<hilo.scrollTop) li.scrollIntoView({block:"start"}); }
  if(!tactil() && !$("#dlg").open && !$("#texto").disabled) $("#texto").focus();
}
function principio(){
  const c=indice.get(canal), caja=$("#inicio"); caja.hidden=hayMas||!canal; if(caja.hidden) return;
  const t=$("#titulo").textContent;
  caja.replaceChildren(emblema(c,true),el("h2",{textContent:t}),el("p",{textContent:c?.server_id?`Este es el principio del canal ${t}.`:`Este es el principio de tu conversación con ${t}.`}));
}
// Dibujo que identifica el chat abierto: la cara del amigo o el tipo de canal
function emblema(c,grande){
  if(c && !c.server_id){ const p=perfiles.get(c.dm_a===yo.id?c.dm_b:c.dm_a), a=avatar(p,true); a.onclick=()=>verPerfil(p.id); return a; }
  return el("span",{className:"placa"+(grande?" grande":"")},icono(esVoz(c)?"voz":c?.private?"candado":c?.readonly?"altavoz":"almohadilla"));
}
function pintarEmblema(){ if(canal) $("#emblema").replaceChildren(emblema(indice.get(canal))); }
async function traerAntes(limite,desde){
  const id=canal, viejo=Math.min(...mensajes.keys());
  let q=db.from("messages").select().eq("channel_id",id).lt("id",viejo); if(desde) q=q.gte("id",desde);
  const m=ok(await q.order("id",{ascending:false}).limit(limite));
  await cargarPerfiles(m.map(x=>x.user_id)); if(canal!==id) return null;
  const ref=$("#mensajes").firstElementChild, antes=ref?.getBoundingClientRect().top;
  m.forEach(x=>pintarMensaje(x)); 
  if(ref) hilo.scrollTop+=ref.getBoundingClientRect().top-antes;
  cargarReacciones(m.map(x=>x.id));
  return m;
}
async function cargarMas(){
  if(!hayMas || cargando || !mensajes.size) return;
  const id=canal; cargando=true;
  try{ const m=await traerAntes(PAGINA); if(m){ hayMas=m.length===PAGINA; principio(); } }catch{}
  if(canal===id) cargando=false;
}
async function saltar(id){
  id=+id; $("#dlg").close();
  if(!mensajes.has(id) && mensajes.size && id<Math.min(...mensajes.keys()) && !cargando){
    const c=canal; cargando=true;
    try{ await traerAntes(1000,id); }catch{} if(canal!==c) return; cargando=false;
  }
  const li=document.getElementById("m"+id);
  if(!li) return avisar("Ese mensaje ya no existe o es demasiado antiguo");
  li.scrollIntoView({block:"center"}); li.classList.remove("destello"); void li.offsetWidth; li.classList.add("destello");
}
const repintar = () => [...mensajes.values()].forEach(m=>pintarMensaje(m));
function quitar(id){
  mensajes.delete(id); adjuntos.delete(id); reacciones.delete(id); citados.set(String(id),null);
  const li=document.getElementById("m"+id), sig=li?.nextElementSibling; li?.remove(); if(sig) agrupar(sig);
  if(respuesta?.id===id) responder(null);
}
// Se baja aquí mismo: el programa de escritorio bloquea los enlaces que llevan a otra web
async function descargar(src,nombreArchivo,b){
  if(b.disabled) return; b.disabled=true; avisar("Descargando…");
  try{
    const r=await fetch(src); if(!r.ok) throw 0;
    const u=URL.createObjectURL(await r.blob()); el("a",{href:u,download:nombreArchivo||"archivo"}).click(); setTimeout(()=>URL.revokeObjectURL(u),60000);
  }catch{ avisar("No se pudo descargar. Inténtalo otra vez"); }
  b.disabled=false;
}
function abrirImagen(src,nombreArchivo){
  $("#visor").replaceChildren(el("img",{src,alt:nombreArchivo}),el("div",{className:"fila"},el("a",{href:src,target:"_blank",rel:"noopener noreferrer",textContent:"Abrir original"}),boton("Descargar",e=>descargar(src,nombreArchivo,e.target)),boton("Cerrar",()=>$("#visor").close())));
  $("#visor").showModal();
}
$("#visor").onclick=e=>{ if(e.target===$("#visor")||e.target.tagName==="IMG") $("#visor").close(); };
const peso = b => b>=1048576 ? (b/1048576).toFixed(1).replace(".",",")+" MB" : Math.ceil((b||0)/1024)+" KB";
let notaSonando=null, lectorAudio=null;
function notaDeVoz(src,m){
  const N=40, t=s=>`${Math.floor(s/60)}:${String(Math.floor(s%60)).padStart(2,"0")}`, a=el("audio",{preload:"none",src}); let dura=0;
  const barras=Array.from({length:N},()=>el("i")), onda=el("span",{className:"onda",title:"Ir a un punto"},...barras), tiempo=el("small",{textContent:" "});
  const b=botonIcono("tocar","Reproducir la nota de voz",()=>{ if(!a.paused) return a.pause(); if(notaSonando&&notaSonando!==a) notaSonando.pause(); notaSonando=a; a.play().catch(()=>avisar("No se pudo reproducir")); });
  const pinta=()=>{ const p=dura?a.currentTime/dura:0; barras.forEach((x,i)=>x.classList.toggle("oida",i<p*N)); tiempo.textContent=t(a.currentTime||dura); };
  const cambia=()=>{ b.replaceChildren(icono(a.paused?"tocar":"pausa")); b.title=a.paused?"Reproducir la nota de voz":"Pausar"; b.setAttribute("aria-label",b.title); pinta(); };
  a.onplay=a.onpause=cambia; a.ontimeupdate=pinta; a.onended=()=>{ a.currentTime=0; cambia(); };
  onda.onclick=e=>{ const c=onda.getBoundingClientRect(); if(dura){ a.currentTime=Math.min(.98,(e.clientX-c.left)/c.width)*dura; pinta(); if(a.paused) b.click(); } };
  if((m.file_size||0)<3e6) (async()=>{
    lectorAudio??=new OfflineAudioContext(1,1,48000);
    const x=await lectorAudio.decodeAudioData(await (await fetch(src)).arrayBuffer()), d=x.getChannelData(0), n=Math.ceil(d.length/N); dura=x.duration;
    const v=barras.map((_,i)=>{ let s=0; const f=Math.min(d.length,(i+1)*n); for(let k=i*n;k<f;k+=8) s+=d[k]*d[k]; return Math.sqrt(s/(n/8)); }), M=Math.max(.004,...v);
    barras.forEach((x,i)=>x.style.height=Math.max(12,Math.sqrt(v[i]/M)*100)+"%"); pinta();
  })().catch(()=>{ tiempo.textContent=peso(m.file_size); });
  return el("div",{className:"nota-voz"},b,el("span",{className:"medio"},onda,tiempo),avatar(perfiles.get(m.user_id)),a);
}
function adjunto(m){
  if(adjuntos.has(m.id)) return adjuntos.get(m.id);
  const caja=el("div",{className:"adjunto"}); adjuntos.set(m.id,caja);
  const tipo=(m.file_type||"").split("/")[0];
  db.storage.from("archivos").createSignedUrl(m.file_path,3600,{}).then(({data})=>{
    if(!data){ caja.textContent="Archivo no disponible"; return; }
    const src=data.signedUrl;
    let pegado=alFinal(); const cargado=()=>{ if(pegado) abajo(); };
    if(tipo==="image") caja.append(el("button",{type:"button",className:"foto",title:"Ampliar",onclick:()=>abrirImagen(src,m.file_name)},el("img",{loading:"lazy",decoding:"async",alt:m.file_name,onload:cargado,src})));
    else if(tipo==="video") caja.append(el("video",{src,controls:true,preload:"metadata",onloadedmetadata:cargado}));
    else if(/^audio\/(webm|ogg)/.test(m.file_type)) caja.append(notaDeVoz(src,m));
    else if(tipo==="audio") caja.append(el("audio",{src,controls:true,preload:"metadata"}));
    else caja.append(el("button",{type:"button",className:"archivo",title:"Descargar",onclick:e=>descargar(src,m.file_name,e.currentTarget)},icono("archivo"),el("span",{textContent:m.file_name}),el("small",{textContent:peso(m.file_size)})));
    if(tipo==="video"||tipo==="audio"&&!/^audio\/(webm|ogg)/.test(m.file_type)) caja.append(boton("Descargar",e=>descargar(src,m.file_name,e.target)));
    cargado();
  });
  return caja;
}
function mencion(u){
  const p=[...perfiles.values()].find(x=>x.username===u); if(!p) return null;
  return el("button",{type:"button",className:"mencion"+(p.id===yo.id?" amí":""),textContent:"@"+nombre(p),onclick:()=>verPerfil(p.id)});
}
// Cita encima de una respuesta: muestra siempre el mensaje real
function cita(id){
  const caja=el("button",{type:"button",className:"cita",onclick:()=>saltar(id)},icono("responder"));
  const poner=m=>{ caja.replaceChildren(icono("responder"),...(m?[el("b",{textContent:nombre(perfiles.get(m.user_id))}),el("span",{className:"corto",textContent:resumen(m)})]:[el("i",{textContent:"Mensaje eliminado"})])); caja.disabled=!m; };
  if(mensajes.has(+id)) poner(mensajes.get(+id));
  else if(citados.has(id)) Promise.resolve(citados.get(id)).then(poner);
  else {
    const p=(async()=>{ const r=await db.from("messages").select().eq("id",+id).eq("channel_id",canal).maybeSingle(); if(r.data) await cargarPerfiles([r.data.user_id]); return r.data||null; })().catch(()=>null);
    citados.set(id,p); p.then(poner);
  }
  return caja;
}
// Vista previa del primer enlace. La pide el servidor: la web enlazada no ve quién lee el chat
const vistas=new Map();
function enlaceDe(t){
  let l=t.replace(/```[\s\S]*?```|`[^`]*`|\|\|[\s\S]+?\|\||<https?:[^>]*>/g," ").match(/https?:\/\/[^\s<>"]+/)?.[0].replace(/[.,;:!?'*_~]+$/,"")||"";
  if(l.endsWith(")") && !l.includes("(")) l=l.replace(/[).,]+$/,"");
  return l.includes("invitacion=")?"":l;
}
function vistaPrevia(url){
  const caja=el("div",{className:"vista",hidden:true});
  const poner=v=>{
    if(!v || !v.titulo&&!v.foto) return;
    const pegado=alFinal(), a=(cls,...h)=>el("a",{href:url,target:"_blank",rel:"noopener noreferrer",className:cls},...h);
    caja.append(el("small",{textContent:v.sitio}),...(v.titulo?[a("",v.titulo)]:[]),...(v.texto?[el("p",{textContent:v.texto})]:[]),
      ...(/^data:image\/(png|jpeg|gif|webp);base64,/.test(v.foto)?[a("foto",el("img",{alt:"",decoding:"async",onload:()=>{ if(pegado) abajo(); },src:v.foto}))]:[]));
    caja.hidden=false; if(pegado) abajo();
  };
  const ya=vistas.get(url);
  if(ya && !ya.then){ poner(ya.v); return caja; }
  const p=ya||db.functions.invoke("vista",{body:{url}}).then(r=>r.error?null:r.data).catch(()=>null).then(v=>{ vistas.set(url,{v}); return v; });
  if(!ya){ if(vistas.size>60) vistas.delete(vistas.keys().next().value); vistas.set(url,p); }
  p.then(poner); return caja;
}
const mismoDia = (a,b) => new Date(a).toDateString()===new Date(b).toDateString();
function dia(f){
  const d=new Date(f), hoy=new Date(), ayer=new Date(); ayer.setDate(hoy.getDate()-1);
  if(mismoDia(d,hoy)) return "Hoy"; if(mismoDia(d,ayer)) return "Ayer";
  return d.toLocaleDateString("es",{day:"numeric",month:"long",...(d.getFullYear()===hoy.getFullYear()?{}:{year:"numeric"})});
}
// Une mensajes seguidos de la misma persona y pone el separador de día
function agrupar(li){
  const m=mensajes.get(+li.id.slice(1)), a=li.previousElementSibling && mensajes.get(+li.previousElementSibling.id.slice(1)); if(!m) return;
  const nuevoDia=!a || !mismoDia(a.created_at,m.created_at);
  if(nuevoDia) li.dataset.dia=dia(m.created_at); else delete li.dataset.dia;
  li.classList.toggle("seguido",!nuevoDia && a.user_id===m.user_id && new Date(m.created_at)-new Date(a.created_at)<5*60000 && !partir(m.content).a);
}
function resumirMensaje(m){
  return el("button",{type:"button",className:"sec resultado",onclick:()=>saltar(m.id)},
    el("small",{textContent:`${nombre(perfiles.get(m.user_id))} · ${new Date(m.created_at).toLocaleString("es",{dateStyle:"short",timeStyle:"short"})}`}),el("span",{textContent:resumen(m)}));
}
function borrar(m){
  confirmar("Borrar mensaje",resumen(m),"Borrar",async()=>{
    ok(await db.from("messages").delete().eq("id",m.id)); if(m.file_path) await db.storage.from("archivos").remove([m.file_path]); quitar(m.id); });
}
// Edita en el propio mensaje y conserva los saltos de línea
function editar(m){
  const li=document.getElementById("m"+m.id), {prefijo,texto}=partir(m.content); if(!li) return;
  const t=el("textarea",{value:texto,maxLength:LARGO-prefijo.length,rows:Math.min(8,texto.split("\n").length)}); t.setAttribute("aria-label","Editar mensaje");
  const cerrar=()=>document.querySelector(`#m${m.id} .edicion`)?.remove();
  const salir=()=>{ cerrar(); pintarMensaje(mensajes.get(m.id)||m); $("#texto").focus(); };
  const guardar=async()=>{
    const v=t.value.trim(); if(!v && !m.file_path) return borrar(m); if(v===texto) return salir();
    const n=ok(await db.from("messages").update({content:prefijo+v,edited_at:new Date().toISOString()}).eq("id",m.id).select().single());
    cerrar(); if(mensajes.has(m.id)) pintarMensaje(n); $("#texto").focus();
  };
  t.onkeydown=e=>{ if(e.key==="Escape"){ e.preventDefault(); salir(); } if(e.key==="Enter"&&!e.shiftKey&&!e.isComposing&&!tactil()){ e.preventDefault(); guardar(); } };
  li.querySelector(".contenido").replaceChildren(t,el("div",{className:"fila edicion"},boton("Cancelar",salir),boton("Guardar",guardar,"")));
  t.focus(); t.setSelectionRange(t.value.length,t.value.length);
}
function pintarMensaje(m){
  const viejo=document.getElementById("m"+m.id), p=perfiles.get(m.user_id), mio=m.user_id===yo.id, f=new Date(m.created_at);
  mensajes.set(m.id,m);
  if(viejo?.querySelector(".edicion") && document.activeElement===viejo.querySelector("textarea")) return; // no pisar lo que se está editando
  const {a,texto}=partir(m.content), hora=f.toLocaleTimeString("es",{hour:"2-digit",minute:"2-digit"});
  const quien=el("button",{type:"button",className:"quien",textContent:nombre(p),onclick:()=>verPerfil(m.user_id)}); quien.style.color=srv.color(m.user_id)||p?.color; if(p?.is_bot) quien.append(el("span",{className:"es-bot",textContent:"BOT"}));
  const cabeza=el("div",{className:"cabeza"},quien,el("time",{dateTime:m.created_at,textContent:hora,title:f.toLocaleString("es")}));
  const acciones=[];
  if(!$("#texto").disabled) acciones.push(botonIcono("responder","Responder",()=>responder(m)));
  if(hayReacciones) acciones.unshift(botonIcono("reaccion","Reaccionar",()=>elegirReaccion(m.id)));
  if(texto) acciones.push(botonIcono("copiar","Copiar texto",async()=>{ try{ await navigator.clipboard.writeText(texto); avisar("Copiado"); }catch{ avisar("No se pudo copiar"); } }));
  if(srv.modera()) acciones.push(botonIcono("fijar",m.pinned?"Quitar de fijados":"Fijar",async()=>{ ok(await db.rpc("pin_message",{m:m.id,v:!m.pinned})); pintarMensaje({...mensajes.get(m.id)||m,pinned:!m.pinned}); }));
  if(mio) acciones.push(botonIcono("editar","Editar",()=>editar(m)));
  if(mio||srv.modera()) acciones.push(botonIcono("borrar","Borrar",()=>borrar(m)));
  const cara=avatar(p); cara.onclick=()=>verPerfil(m.user_id);
  const contenido=el("div",{className:"contenido"+(texto&&soloEmojis(texto)?" enorme":"")},...formatear(texto,u=>m.everyone&&TODOS.test(u)?el("span",{className:"mencion amí",textContent:"@"+u}):mencion(u)));
  if(m.edited_at) contenido.append(el("small",{className:"marca",textContent:" (editado)"}));
  const cuerpo=el("div",{className:"cuerpo"},cabeza,contenido);
  if(a) cuerpo.prepend(cita(a));
  if(m.card?.cmd && m.user_id===BOT){ const q=el("small",{className:"uso",textContent:`${nombre(perfiles.get(m.card.by))} ha usado /${m.card.cmd}`}); cuerpo.prepend(q); if(!perfiles.has(m.card.by)) cargarPerfiles([m.card.by]).then(()=>{ q.textContent=`${nombre(perfiles.get(m.card.by))} ha usado /${m.card.cmd}`; }); }
  if(m.card?.buttons && m.user_id===BOT) cuerpo.append(botones(m));
  if(m.pinned) cabeza.append(icono("fijar"));
  if(m.file_path) cuerpo.append(adjunto(m));
  const enlace=bloqueados.has(m.user_id)&&!destapados.has(m.id)?"":enlaceDe(texto); if(enlace) cuerpo.append(vistaPrevia(enlace));
  if(bloqueados.has(m.user_id) && !destapados.has(m.id)) cuerpo.replaceChildren(cabeza,el("button",{type:"button",className:"tapado",textContent:"Mensaje de alguien a quien has bloqueado. Pulsa para verlo.",onclick:()=>{ destapados.add(m.id); pintarMensaje(m); }}));
  else { const f=filaReacciones(m.id); if(f) cuerpo.append(f); }
  const li=el("li",{id:"m"+m.id,className:(mio?"mio":"")+(!mio&&meNombra(m)?" nombrado":"")+(viejo?.classList.contains("corte")?" corte":"")},
    cara,el("time",{className:"alado",textContent:hora}),cuerpo,el("div",{className:"acciones"},...acciones));
  li.onclick=e=>{ if(tactil() && !e.target.closest("button,a,video,audio,textarea")){ const t=li.classList.contains("tocado"); document.querySelectorAll(".tocado").forEach(x=>x.classList.remove("tocado")); li.classList.toggle("tocado",!t); } };
  if(viejo) viejo.replaceWith(li);
  else {
    // Los mensajes van siempre por orden de número, lleguen como lleguen
    const ol=$("#mensajes"); let sig=null;
    if(ol.firstElementChild && +ol.firstElementChild.id.slice(1)>m.id) sig=ol.firstElementChild;
    else for(let x=ol.lastElementChild; x && +x.id.slice(1)>m.id; x=x.previousElementSibling) sig=x;
    ol.insertBefore(li,sig);
  }
  agrupar(li); if(li.nextElementSibling) agrupar(li.nextElementSibling);
}
function responder(m){
  respuesta=m; const c=$("#respondiendo"); c.hidden=!m; $("#texto").maxLength=LARGO-(m?citar(m,perfiles.get(m.user_id)?.username||"usuario").length:0);
  if(!m) return c.replaceChildren();
  c.replaceChildren(icono("responder"),el("span",{className:"corto",textContent:`Respondes a ${nombre(perfiles.get(m.user_id))}: ${resumen(m)}`}),botonIcono("cerrar","Cancelar respuesta",()=>responder(null)));
  $("#texto").focus();
}
$("#buscar").onclick=()=>{
  if(!canal) return;
  const id=canal, i=el("input",{placeholder:"Palabra o frase",maxLength:100}), lista=el("div",{className:"resultados"}); let reloj, vez=0;
  i.setAttribute("aria-label","Buscar mensajes");
  i.oninput=()=>{ clearTimeout(reloj); reloj=setTimeout(async()=>{
    const q=i.value.trim(), mia=++vez; if(q.length<2) return lista.replaceChildren();
    const m=ok(await db.from("messages").select().eq("channel_id",id).ilike("content",`%${q.replace(/[\\%_]/g,"\\$&")}%`).order("id",{ascending:false}).limit(40));
    await cargarPerfiles(m.map(x=>x.user_id)); if(mia!==vez) return;
    lista.replaceChildren(...(m.length?m.map(resumirMensaje):[el("p",{textContent:"No hay mensajes con ese texto."})]));
  },250); };
  dialogo("Buscar en "+$("#titulo").textContent,i,lista); i.focus();
};

/* ---------- enviar y adjuntar ---------- */
function anadir(archivos){
  if(!canal || $("#texto").disabled) return avisar("Abre un chat en el que puedas escribir");
  for(const f of archivos){
    if(f.size>MAX) avisar(f.name+" supera los 50 MB");
    else if(pendientes.length<10) pendientes.push(f); else avisar("Máximo 10 archivos a la vez");
  }
  pintarPendientes(); $("#texto").focus();
}
const miniaturas=new WeakMap();
const soltarMini = f => { if(miniaturas.has(f)){ URL.revokeObjectURL(miniaturas.get(f)); miniaturas.delete(f); } };
function pintarPendientes(){
  $("#pendientes").replaceChildren(...pendientes.map((f,i)=>{
    let vista=icono("archivo");
    if(f.type.startsWith("image/")){ if(!miniaturas.has(f)) miniaturas.set(f,URL.createObjectURL(f)); vista=el("img",{src:miniaturas.get(f),alt:""}); }
    return el("div",{className:"pendiente"},vista,el("span",{className:"corto",textContent:f.name}),el("small",{textContent:peso(f.size)}),botonIcono("cerrar","Quitar "+f.name,()=>{soltarMini(f);pendientes.splice(i,1);pintarPendientes()}));
  }));
}
// Los envíos van en cola: se puede seguir escribiendo mientras sube un archivo
let salida=Promise.resolve();
$("#enviar").onsubmit=e=>{
  e.preventDefault(); cerrarSugerencias();
  const texto=$("#texto").value.trim(), destino=canal, cola=[...pendientes], cit=respuesta;
  if(!destino || $("#texto").disabled || (!texto && !cola.length)) return;
  $("#texto").value=""; crecer(); pendientes=[]; pintarPendientes(); responder(null); $("#emojis").hidden=true;
  salida=salida.then(()=>mandar(destino,texto,cola,cit));
};
// Comandos con /: los hace la base de datos. Si no conoce la orden, se envía como un mensaje normal
async function comando(destino,texto){
  const r=await db.rpc("bot_run",{c:destino,t:texto});
  if(r.error){ if(/bot_run/.test(r.error.message)) return false; throw r.error; }
  if(!r.data) return false;
  if(r.data.t) susurro(destino,r.data.t); return true;
}
const BOT="b0700000-0000-4000-8000-000000000000", ordenes=new Map(); // canal -> comandos que se pueden usar en él
async function cargarOrdenes(id){ if(!indice.get(id)?.server_id) return; const r=await db.rpc("bot_menu",{c:id}); if(Array.isArray(r.data)) ordenes.set(id,r.data); }
function susurro(id,t){
  $("#susurro")?.remove(); if(id!==canal) return avisar(t.replace(/\*\*/g,""));
  const n=el("div",{id:"susurro"},el("small",{textContent:"RespawnIA · Solo lo ves tú"}),el("div",{className:"contenido"},...formatear(t,mencion)),boton("Descartar",()=>n.remove(),"plano"));
  $("#mensajes").after(n); abajo();
}
async function pulsarBoton(m,b,v){
  const r=await db.rpc("bot_press",{m,b,v:v??null}); if(r.error){ avisar(r.error.message); return false; }
  const d=r.data; if(!d) return true;
  if(d.form){
    const campos=d.form.c.map(c=>[c.id,el("textarea",{rows:d.form.c.length>1?2:4,maxLength:1000}),c.t]);
    const mandarlo=boton(d.form.b,async()=>{ mandarlo.disabled=true; if(await pulsarBoton(m,b,Object.fromEntries(campos.map(([k,n])=>[k,n.value.trim()])))) $("#dlg").close(); mandarlo.disabled=false; },"");
    return dialogo(d.form.t,...(d.form.n?[el("p",{textContent:d.form.n})]:[]),...campos.map(([,n,t])=>el("label",{},t,n)),mandarlo);
  }
  if(d.ir){ await cargarIndice(); await irA(d.ir); }
  if(d.t) avisar(d.t.replace(/\*\*/g,""));
  return true;
}
const botones=m=>el("div",{className:"botones"},...m.card.buttons.map(b=>{ const x=boton(b.t,()=>pulsarBoton(m.id,b.id),"b-"+b.c); x.disabled=!!b.off; return x; }));
// /tts: quien está en la llamada de ese canal oye lo que se escribe
function leerVoz(m){
  if(!window.speechSynthesis || tel.canal()!==m.channel_id) return;
  if(m.user_id===BOT) return void(/^(⏭️|🔇)/u.test(m.content)&&speechSynthesis.cancel());
  const t=partir(m.content).texto.replace(/https?:\/\/\S+/g,"un enlace").replace(/\|\|[\s\S]+?\|\|/g,"").replace(/[*_~`|]/g,"").trim();
  if(!t || !indice.get(m.channel_id)?.tts || bloqueados.has(m.user_id)) return;
  const v=new SpeechSynthesisUtterance(`${nombre(perfiles.get(m.user_id))} dice: ${t.slice(0,300)}`); v.lang="es-ES"; speechSynthesis.speak(v);
}
async function mandar(destino,texto,cola,cit){
  const reloj=setTimeout(()=>$("#mandar").classList.add("ocupado"),300);
  let i=0;
  try{
    if(!cola.length && /^\/\S/.test(texto) && indice.get(destino)?.server_id && await comando(destino,texto)) return;
    do{
      const f=cola[i], fila={channel_id:destino,content:i===0?(cit?citar(cit,perfiles.get(cit.user_id)?.username||"usuario"):"")+texto:""};
      if(f){
        const ext=(f.name.split(".").pop()||"bin").replace(/[^a-z0-9]/gi,"").slice(0,8);
        const ruta=`${destino}/${yo.id}/${crypto.randomUUID()}.${ext}`;
        const s=await db.storage.from("archivos").upload(ruta,f,{contentType:f.type||"application/octet-stream"});
        if(s.error) throw s.error;
        Object.assign(fila,{file_path:ruta,file_name:f.name.slice(-200),file_type:(f.type||"").slice(0,100),file_size:f.size});
      }
      const r=await db.from("messages").insert(fila).select().single(); if(r.error) throw r.error;
      visto=Math.max(visto,r.data.id); guardarLeidos();
      if(i===0) Sonidos.tocar("enviar");
      if(destino===canal){ pintarMensaje(r.data); abajo(); }
      if(f) soltarMini(f);
    } while(++i<cola.length);
  }catch(x){
    // Nada se pierde: vuelve al cuadro de texto, o al borrador si ya se cambió de chat
    const resto=cola.slice(i), t=i===0?texto:"", junta=(a,b)=>[a,b].filter(Boolean).join("\n").slice(0,LARGO);
    if(destino===canal){
      $("#texto").value=junta(t,$("#texto").value); pendientes=[...resto,...pendientes]; pintarPendientes(); if(i===0&&cit&&!respuesta) responder(cit); crecer();
    } else { const b=borradores.get(destino)||{texto:"",pendientes:[]}; borradores.set(destino,{texto:junta(t,b.texto),pendientes:[...resto,...b.pendientes],respuesta:b.respuesta||(i===0?cit:null)}); }
    avisar("No se pudo enviar: "+traducir(x.message));
  }
  finally{ clearTimeout(reloj); $("#mandar").classList.remove("ocupado"); }
}
function crecer(){ const t=$("#texto"); t.style.height="auto"; t.style.height=t.scrollHeight+"px"; }
let ultimo=0;
$("#texto").oninput=()=>{
  crecer(); sugerir();
  if(sala && yo.status!=="invisible" && Date.now()-ultimo>1500){ ultimo=Date.now(); sala.send({type:"broadcast",event:"escribe",payload:{n:nombre(yo)}}); }
};

/* sugerencias al escribir @nombre o :emoji */
let sug=[], elegida=0;
function cerrarSugerencias(){ sug=[]; $("#sugerencias").hidden=true; }
function sugerir(){
  const t=$("#texto"), m=/(?:^|\s)([@:])([\p{L}\p{N}_]*)$/u.exec(t.value.slice(0,t.selectionStart)); sug=[]; elegida=0;
  const orden=/^\/(\S*)( ?)/.exec(t.value);
  if(orden && !m) sug=sugerirOrden(t,orden);
  else if(m && (m[1]==="@" || !orden)){
    const q=llano(m[2]), largo=m[2].length+1;
    if(m[1]==="@"){
      const c=indice.get(canal), ids=srv.miembros()||[c?.dm_a,c?.dm_b];
      sug=ids.filter(i=>i&&i!==yo.id).map(i=>perfiles.get(i)).filter(p=>p&&(p.username.startsWith(q)||llano(nombre(p)).includes(q))).slice(0,8)
        .map(p=>({v:"@"+p.username+" ",largo,nodos:()=>[avatar(p),el("span",{textContent:nombre(p)}),el("small",{textContent:"@"+p.username})]}));
      if(srv.todos()&&"todos".startsWith(q)) sug.unshift({v:"@todos ",largo,nodos:()=>[icono("amigos"),el("span",{textContent:"@todos"}),el("small",{textContent:"Avisa a todo el canal"})]});
    } else if(q.length>1) sug=EMOJIS.filter(x=>llano(x.n).startsWith(q)).slice(0,8).map(x=>({v:x.e+" ",largo,nodos:()=>[el("span",{textContent:x.e}),el("span",{textContent:x.n})]}));
  }
  pintarSugerencias();
}
function sugerirOrden(t,[,n,espacio]){
  const l=ordenes.get(canal)||[], antes=t.value.slice(0,t.selectionStart);
  if(!espacio) return l.filter(x=>x.n.startsWith(llano(n))).slice(0,8).map(x=>({v:"/"+x.n+(x.o?.length?" ":""),largo:antes.length,listo:n===x.n&&!x.o?.some(o=>o.r),
    nodos:()=>[el("b",{textContent:"/"+x.n}),el("span",{className:"corto",textContent:x.d}),el("small",{textContent:x.b})]}));
  const c=l.find(x=>x.n===n.toLowerCase()); if(!c?.o) return [];
  const abierta=c.o.map(o=>({o,i:Math.max(antes.lastIndexOf(" "+o.n+":"),antes.lastIndexOf(" "+o.n+" :"))})).filter(x=>x.i>=0).sort((a,b)=>b.i-a.i)[0]?.o||(c.o.length===1?c.o[0]:null);
  const q=/(\S*)$/.exec(antes)[1], pal=llano(q.split(":").pop());
  if(abierta?.t==="opcion" && !abierta.v.includes(pal)) return abierta.v.filter(v=>llano(v).startsWith(pal)).map(v=>({v:v+" ",largo:pal.length,suave:true,nodos:()=>[el("b",{textContent:v}),el("small",{textContent:abierta.d})]}));
  return c.o.filter(o=>!new RegExp("\\s"+o.n+"\\s*:","i").test(t.value) && o.n.startsWith(llano(q))).map(o=>({v:o.n+": ",largo:q.length,suave:true,nodos:()=>[el("b",{textContent:o.n}),el("span",{className:"corto",textContent:o.d}),el("small",{textContent:o.r?"obligatorio":"opcional"})]}));
}
function pintarSugerencias(){
  $("#sugerencias").hidden=!sug.length;
  $("#sugerencias").replaceChildren(...sug.map((s,i)=>el("button",{type:"button",role:"option",ariaSelected:String(i===elegida),className:"sec opcion"+(i===elegida?" activo":""),onmousedown:e=>e.preventDefault(),onclick:()=>usarSugerencia(i)},...s.nodos())));
}
function usarSugerencia(i){ const t=$("#texto"), s=sug[i]; t.setRangeText(s.v,t.selectionStart-s.largo,t.selectionStart,"end"); cerrarSugerencias(); crecer(); t.focus(); if(t.value.startsWith("/")) sugerir(); }
$("#texto").onkeydown=e=>{
  if(e.isComposing) return;
  if(sug.length){
    if(e.key==="ArrowDown"||e.key==="ArrowUp"){ e.preventDefault(); elegida=(elegida+(e.key==="ArrowDown"?1:-1)+sug.length)%sug.length; sug.forEach(s=>{ s.suave=false; }); return pintarSugerencias(); }
    if(e.key==="Tab"||(e.key==="Enter"&&!sug[elegida].suave&&!sug[elegida].listo)){ e.preventDefault(); return usarSugerencia(elegida); }
    if(e.key==="Escape"){ e.preventDefault(); return cerrarSugerencias(); }
  }
  if(e.key==="Enter" && !e.shiftKey && !tactil()){ e.preventDefault(); $("#enviar").requestSubmit(); }
  else if(e.key==="Escape" && respuesta) responder(null);
  else if(e.key==="ArrowUp" && !e.target.value){ const m=[...mensajes.values()].filter(x=>x.user_id===yo.id&&partir(x.content).texto).sort((a,b)=>b.id-a.id)[0]; if(m){ e.preventDefault(); editar(m); } }
};
$("#texto").onblur=()=>setTimeout(cerrarSugerencias,150);
document.addEventListener("keydown",e=>{
  if((e.ctrlKey||e.metaKey) && e.key.toLowerCase()==="k" && yo){ e.preventDefault(); if(!$("#visor").open) saltador(); }
});
$("#texto").onpaste=e=>{ if(e.clipboardData.files.length){ e.preventDefault(); anadir(e.clipboardData.files); } };
$("#adjuntar").onclick=()=>$("#archivo").click();
const archivo=el("input",{id:"archivo",type:"file",multiple:true,hidden:true,onchange:e=>{ anadir(e.target.files); e.target.value=""; }}); $("main").append(archivo);
const zona=$("main");
zona.ondragover=e=>{ if(!e.dataTransfer.types.includes("Files")) return; e.preventDefault(); hilo.classList.add("soltar"); };
zona.ondragleave=()=>hilo.classList.remove("soltar");
zona.ondrop=e=>{ zona.ondragleave(); if(!e.dataTransfer.files.length) return; e.preventDefault(); anadir(e.dataTransfer.files); };
$("#captura").onclick=async()=>{
  let flujo;
  try{
    flujo=await navigator.mediaDevices.getDisplayMedia({video:true});
    const v=el("video",{srcObject:flujo,muted:true}); await v.play();
    await new Promise(r=>setTimeout(r,300));
    const c=el("canvas",{width:v.videoWidth,height:v.videoHeight}); c.getContext("2d").drawImage(v,0,0);
    const blob=await new Promise(r=>c.toBlob(r,"image/png"));
    anadir([new File([blob],"captura.png",{type:"image/png"})]);
  }catch(x){ if(x.name!=="NotAllowedError") avisar("Tu dispositivo no permite capturar aquí. Adjunta la captura con el clip."); }
  flujo?.getTracks().forEach(t=>t.stop());
};
$("#voz").onclick=async()=>{
  if(grabadora) return grabadora.stop();
  let flujo;
  try{
    flujo=await tel.pedirMicro(); const trozos=[], b=$("#voz"), inicio=Date.now();
    const contar=()=>{ const s=Math.floor((Date.now()-inicio)/1000); b.dataset.tiempo=`${Math.floor(s/60)}:${String(s%60).padStart(2,"0")}`; };
    grabadora=new MediaRecorder(flujo);
    grabadora.ondataavailable=e=>trozos.push(e.data);
    const reloj=setInterval(contar,500);
    grabadora.onstop=()=>{
      const tipo=grabadora.mimeType.split(";")[0];
      clearInterval(reloj); delete b.dataset.tiempo; b.title="Nota de voz"; b.replaceChildren(icono("micro"));
      flujo.getTracks().forEach(t=>t.stop()); grabadora=null; b.classList.remove("grabando");
      anadir([new File(trozos,"nota-de-voz."+(tipo.includes("mp4")?"m4a":"webm"),{type:tipo})]);
    };
    grabadora.start(); contar(); b.classList.add("grabando"); b.title="Terminar la nota de voz"; b.replaceChildren(icono("parar"));
  }catch{ flujo?.getTracks().forEach(t=>t.stop()); grabadora=null; avisar("No se pudo usar el micrófono"); }
};

/* selector de emojis */
function pintarEmojis(q=""){
  const usar=x=>{ const t=$("#texto"); if(reaccionando){ const id=reaccionando; reaccionando=null; $("#emojis").hidden=true; return reaccionar(id,x); } if(t.disabled) return; t.setRangeText(x,t.selectionStart,t.selectionEnd,"end"); crecer(); if(!tactil()) t.focus();
    guardado.poner("emojis",[x,...guardado.leer("emojis",[]).filter(y=>y!==x)].slice(0,16)); };
  const b=(e,n)=>el("button",{type:"button",className:"plano",textContent:e,title:n,onclick:()=>usar(e)});
  const grupos=q?[["Resultados",EMOJIS.filter(x=>llano(x.n).includes(llano(q)))]]
    :[["Recientes",guardado.leer("emojis",[]).map(e=>({e,n:EMOJIS.find(x=>x.e===e)?.n||""}))],...["Caras","Gestos","Juego","Símbolos"].map(g=>[g,EMOJIS.filter(x=>x.grupo===g)])];
  $("#emojis .rejas").replaceChildren(...grupos.filter(g=>g[1].length).flatMap(([t,l])=>[el("h3",{textContent:t}),el("div",{className:"reja"},...l.map(x=>b(x.e,x.n)))]));
}
const filtro=el("input",{placeholder:"Buscar emoji",oninput:e=>pintarEmojis(e.target.value.trim())}); filtro.setAttribute("aria-label","Buscar emoji");
$("#emojis").append(filtro,el("div",{className:"rejas"}));
$("#cara").onclick=()=>{ const c=$("#emojis"); reaccionando=null; c.hidden=!c.hidden; if(!c.hidden){ filtro.value=""; pintarEmojis(); if(!tactil()) filtro.focus(); } };
$("#emojis").onkeydown=e=>{ if(e.key==="Escape"){ reaccionando=null; $("#emojis").hidden=true; $("#texto").focus(); } if(e.key==="Enter"&&e.target===filtro){ e.preventDefault(); $("#emojis .reja button")?.click(); } };
document.addEventListener("pointerdown",e=>{ if(!e.target.closest("#emojis,#cara")) $("#emojis").hidden=true; });
$("#menu").onclick=()=>$("#app").classList.toggle("abierto");

/* ---------- temas ---------- */
function dialogoTema(){
  const d=$("#dlg"), y=d.classList.contains("lateral")?d.scrollTop:0;
  const cambiar=(k,v)=>guardarTema({...tema,nombre:tema.nombre,[k]:v}), fallo=()=>avisar("No cabe más en la memoria del navegador: el fondo se perderá al cerrar");
  const opciones=(lista,clave,fn=v=>cambiar(clave,v),sel=tema[clave])=>el("select",{onchange:e=>fn(e.target.value)},...lista.map(f=>el("option",{value:f,textContent:NOMBRES[f]||AJUSTES[f],selected:f===sel})));
  const barra=(t,min,max,v,fn,u="")=>{ const o=el("output",{textContent:v+u}); return el("label",{},el("span",{className:"par"},t,o),el("input",{type:"range",min,max,value:v,oninput:e=>{ o.textContent=e.target.value+u; fn(+e.target.value); }})); };
  const usarImagen=async f=>{ if(!f) return; try{ guardarFondo({imagen:await prepararFondo(f)},fallo); dialogoTema(); }catch(x){ avisar(x.message||"No se pudo leer esa imagen"); } };
  const elegir=()=>el("input",{type:"file",accept:"image/png,image/jpeg,image/gif,image/webp",onchange:e=>usarImagen(e.target.files[0])}).click();
  const marco=el("button",{type:"button",className:"subir"+(fondo.imagen?" puesta":""),onclick:elegir},el("span",{textContent:fondo.imagen?"Cambiar imagen":"Poner una imagen de fondo"}),...(fondo.imagen?[]:[el("small",{textContent:"Pulsa aquí o arrastra una foto o un GIF"})]));
  marco.ondragover=e=>{ e.preventDefault(); e.stopPropagation(); marco.classList.add("encima"); }; marco.ondragleave=()=>marco.classList.remove("encima");
  marco.ondrop=e=>{ e.preventDefault(); e.stopPropagation(); marco.classList.remove("encima"); usarImagen(e.dataTransfer.files[0]); };
  const deFondo=!fondo.imagen?[]:[
    boton("Sacar los colores de la imagen",async()=>{ try{ guardarTema(await temaDeImagen(fondo.imagen)); dialogoTema(); }catch{ avisar("No se pudieron leer los colores"); } },""),
    barra("Transparencia de los paneles",0,85,100-fondo.paneles,v=>guardarFondo({paneles:100-v},fallo)," %"),
    barra("Oscurecer",0,90,fondo.oscuro,v=>guardarFondo({oscuro:v},fallo)," %"), barra("Desenfocar",0,30,fondo.borroso,v=>guardarFondo({borroso:v},fallo)),
    el("label",{},"Colocación",opciones(Object.keys(AJUSTES),"",v=>guardarFondo({ajuste:v},fallo),fondo.ajuste)),
    boton("Quitar la imagen",()=>{ guardarFondo({...FONDO}); dialogoTema(); })];
  const rapidos=el("div",{className:"colores"},...LISTOS.map(t=>{
    const b=boton("",()=>{guardarTema(t);dialogoTema()},"muestra"+(t.nombre===tema.nombre?" activo":""));
    b.style.cssText=`background:linear-gradient(135deg,${t.fondo} 55%,${t.acento});color:${t.efecto==="cristal"?"#fff":t.texto};font-family:${FUENTES[t.fuente]}`; b.append(el("span",{textContent:t.nombre}));
    const p=el("i"); p.style.background=t.acento2; b.append(p); return b; }));
  const colores=el("div",{className:"colores"},...COLORES.map(c=>el("label",{},NOMBRES[c],el("input",{type:"color",value:tema[c],oninput:e=>cambiar(c,e.target.value)}))));
  const compacto=el("input",{type:"checkbox",checked:tema.compacto,onchange:e=>cambiar("compacto",e.target.checked)});
  const instalar=()=>el("input",{type:"file",accept:".tema,application/json",onchange:async e=>{
    const f=e.target.files[0]; if(!f) return;
    try{ if(f.size>4.5e6) throw new Error("Tema demasiado grande"); const t=JSON.parse(await f.text()); guardarTema(t); if(t?.fondoApp) guardarFondo(validarFondo(t.fondoApp),fallo); dialogoTema(); avisar("Tema instalado: "+tema.nombre); }
    catch(x){ avisar(x instanceof SyntaxError?"Ese archivo no es un tema de Respawn":x.message); }
  }}).click();
  const exportar=async()=>{
    const n=await pedir("Nombre del tema",tema.nombre,30); if(!n) return; cambiar("nombre",n);
    const u=URL.createObjectURL(new Blob([JSON.stringify({...tema,...(fondo.imagen?{fondoApp:fondo}:{})},null,1)],{type:"application/json"}));
    el("a",{href:u,download:(n.replace(/[^\p{L}\p{N} _-]/gu,"")||"tema")+".tema"}).click(); setTimeout(()=>URL.revokeObjectURL(u),5000);
  };
  const titulo=subtitulo;
  (temaAparte?(...x)=>dialogo("Personalizar",...x):(...x)=>mios("Apariencia",...x))(titulo("Fondo"),marco,...deFondo,titulo("Temas"),rapidos,titulo("Tus colores"),colores,
    titulo("Estilo"),el("label",{},"Efecto",opciones(EFECTOS,"efecto")),el("label",{},"Letra",opciones(Object.keys(FUENTES),"fuente")),
    barra("Redondez",0,24,tema.radio,v=>cambiar("radio",v)),el("label",{className:"linea"},compacto,el("span",{},"Mensajes compactos",el("small",{textContent:"Caben más en pantalla"}))),
    titulo("Compartir"),el("div",{className:"fila"},boton("Guardar mi tema",exportar),boton("Instalar un .tema",instalar)),
    el("small",{textContent:"El archivo incluye tus colores y tu imagen. Pásaselo a un amigo y tendrá tu misma app."}),
    boton("Volver al original",()=>confirmar("Volver al original","Se quitarán tus colores y tu imagen de fondo.","Restaurar",()=>{ guardarTema(BASE); guardarFondo({...FONDO}); })));
  if(temaAparte){ d.classList.add("lateral"); d.scrollTop=y; }
}
entrar().catch(x=>{ console.error(x); if(!yo){ $("#login").hidden=false; $("#aviso").textContent="No se pudo conectar. Recarga para reintentarlo."; } });
}
if("serviceWorker" in navigator && location.protocol.startsWith("http")) navigator.serviceWorker.register("sw.js").catch(x=>console.info("Sin copia para usar sin conexión:",x.message));

