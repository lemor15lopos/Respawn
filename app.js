const $ = s => document.querySelector(s);
// El texto de los usuarios se inserta siempre como texto, nunca como HTML
function el(tag, props={}, ...hijos){ const e=Object.assign(document.createElement(tag),props); e.append(...hijos); return e; }
const boton = (txt, fn, cls="sec") => el("button",{type:"button",textContent:txt,className:cls,onclick:fn});
const MAX = 50*1024*1024;
const ESTADOS = {online:"En línea",ausente:"Ausente",ocupado:"Ocupado",invisible:"Invisible"};

if(!window.supabase || !window.CONFIG || CONFIG.url.includes("SU-PROYECTO")){
  $("#login").hidden=false;
  $("#aviso").textContent = window.supabase ? "Falta configurar config.js (ver LEEME.md)" : "Sin conexión";
  $("#login").onsubmit = e=>e.preventDefault();
} else iniciar();

function iniciar(){
const db = supabase.createClient(CONFIG.url, CONFIG.key);
let srv, refresco, yo, canal=null, vista="amigos", vivo, sala=null, turno=0, pendientes=[], grabadora=null;
const perfiles=new Map(), enLinea=new Map(), sinLeer=new Map(), mensajes=new Map();
const ok = r => { if(r.error){ avisar(r.error.message); throw r.error; } return r.data; };
const nombre = p => p ? (p.display_name||p.username) : "?";
const publica = ruta => db.storage.from("perfiles").getPublicUrl(ruta).data.publicUrl;

/* ---------- ventanas ---------- */
function dialogo(titulo,...nodos){
  $("#dlg").replaceChildren(el("form",{onsubmit:e=>e.preventDefault()},el("h2",{textContent:titulo}),...nodos,boton("Cerrar",()=>$("#dlg").close())));
  if(!$("#dlg").open) $("#dlg").showModal();
}
const avisar = t => dialogo("Aviso",el("p",{textContent:t}));
function pedir(titulo,valor="",max=40){
  return new Promise(res=>{
    const i=el("input",{value:valor,maxLength:max});
    let dado=null;
    const listo=()=>{dado=i.value.trim()||null;$("#dlg").close()};
    i.onkeydown=e=>{if(e.key==="Enter"){e.preventDefault();listo()}};
    $("#dlg").addEventListener("close",()=>res(dado),{once:true});
    dialogo(titulo,i,boton("Aceptar",listo,"")); i.focus(); i.select();
  });
}

/* ---------- perfiles ---------- */
function avatar(p,conEstado){
  const a=el("span",{className:"ava "+(p.frame||"")});
  if(p.avatar_path) a.style.backgroundImage=`url("${publica(p.avatar_path)}")`;
  else { a.textContent=nombre(p)[0].toUpperCase(); a.style.color=p.color; }
  if(conEstado) a.append(el("i",{className:enLinea.get(p.id)||""}));
  return a;
}
function portada(p){
  const d=el("div",{className:"portada"}); d.style.backgroundColor=p.banner_color;
  if(p.banner_path) d.style.backgroundImage=`url("${publica(p.banner_path)}")`;
  return d;
}
async function cargarPerfiles(ids,refrescar){
  const faltan=[...new Set(ids)].filter(i=>refrescar||!perfiles.has(i));
  if(faltan.length) ok(await db.from("profiles").select().in("id",faltan)).forEach(p=>perfiles.set(p.id,p));
}
async function verPerfil(id){
  if(id===yo.id) return editarPerfil();
  await cargarPerfiles([id],true);
  const p=perfiles.get(id), n=el("h3",{textContent:nombre(p)}); n.style.color=p.color;
  dialogo("Perfil",portada(p),avatar(p,true),n,
    el("small",{textContent:`@${p.username} · ${ESTADOS[enLinea.get(id)]||"Desconectado"}`}),el("p",{textContent:p.bio}));
}
async function subirImagen(f,tipo){
  if(!f) return null;
  if(!/^image\/(png|jpeg|gif|webp)$/.test(f.type) || f.size>3*1024*1024){ throw new Error("Imagen PNG, JPG, GIF o WEBP de 3 MB como máximo"); }
  const ruta=`${yo.id}/${tipo}-${Date.now()}.${f.type.split("/")[1]}`;
  const r=await db.storage.from("perfiles").upload(ruta,f,{contentType:f.type}); if(r.error) throw r.error;
  return ruta;
}
function editarPerfil(){
  const campo=(t,n)=>el("label",{},t,n);
  const mote=el("input",{value:yo.display_name||"",maxLength:30,placeholder:yo.username});
  const bio=el("textarea",{value:yo.bio,maxLength:200,rows:3});
  const color=el("input",{type:"color",value:yo.color}), fondo=el("input",{type:"color",value:yo.banner_color});
  const opciones=(obj,sel)=>el("select",{},...Object.entries(obj).map(([v,t])=>el("option",{value:v,textContent:t,selected:v===sel})));
  const estado=opciones(ESTADOS,yo.status);
  const marco=opciones({ninguno:"Sin marco",neon:"Neón",fuego:"Fuego",arcoiris:"Arcoíris"},yo.frame);
  const foto=el("input",{type:"file",accept:"image/*"}), tapa=el("input",{type:"file",accept:"image/*"});
  const guardar=boton("Guardar perfil",async()=>{
    guardar.disabled=true;
    try{
      const cambios={display_name:mote.value.trim(),bio:bio.value,color:color.value,banner_color:fondo.value,status:estado.value,frame:marco.value};
      const a=await subirImagen(foto.files[0],"avatar"), b=await subirImagen(tapa.files[0],"portada");
      if(a) cambios.avatar_path=a; if(b) cambios.banner_path=b;
      const viejas=[a&&yo.avatar_path,b&&yo.banner_path].filter(Boolean);
      Object.assign(yo,ok(await db.from("profiles").update(cambios).eq("id",yo.id).select().single()));
      if(viejas.length) await db.storage.from("perfiles").remove(viejas);
      anunciar(); $("#dlg").close(); pintarLista(); if(canal) repintar();
    }catch(x){ avisar(x.message); }
  },"");
  dialogo("Tu perfil",portada(yo),avatar(yo),campo("Nombre visible",mote),campo("Sobre ti",bio),campo("Estado",estado),
    campo("Foto de perfil",foto),campo("Portada",tapa),campo("Marco",marco),campo("Color del nombre",color),campo("Color de portada",fondo),
    guardar,boton("Cerrar sesión",async()=>{await db.auth.signOut();location.reload()}));
}

/* ---------- entrada ---------- */
$("#login").onsubmit = async e=>{
  e.preventDefault();
  const email=$("#email").value, password=$("#clave").value;
  let r;
  if(e.submitter?.value==="crear"){
    const username=$("#usuario").value.trim().toLowerCase();
    if(!/^[a-z0-9_]{3,20}$/.test(username)) return $("#aviso").textContent="Usuario: 3-20 letras, números o _";
    r = await db.auth.signUp({email,password,options:{data:{username}}});
    if(!r.error && !r.data.session) return $("#aviso").textContent="Revisa tu correo para confirmar la cuenta";
  } else r = await db.auth.signInWithPassword({email,password});
  if(r.error) return $("#aviso").textContent=r.error.message;
  entrar();
};
function anunciar(){ if(yo.status==="invisible") vivo.untrack(); else vivo.track({estado:yo.status}); }

async function entrar(){
  const {data:{session}} = await db.auth.getSession();
  if(!session){ $("#login").hidden=false; return; }
  yo = ok(await db.from("profiles").select().eq("id",session.user.id).single());
  perfiles.set(yo.id,yo);
  $("#login").hidden=true; $("#app").hidden=false; $("#app").classList.add("abierto");
  if(yo.status===undefined) avisar("Falta ejecutar mejoras.sql en Supabase (SQL Editor).");
  srv=Servidores({db,ok,dialogo,pedir,avisar,avatar,nombre,perfiles,cargarPerfiles,publica,subirImagen,verPerfil,cerrarChat,pintarRail,
    yo:()=>yo, canal:()=>canal, refrescar, irAAmigos:()=>{vista="amigos";cerrarChat();pintarRail();pintarLista()}});
  vivo=db.channel("vivo",{config:{presence:{key:yo.id}}});
  vivo.on("presence",{event:"sync"},()=>{
      enLinea.clear();
      for(const [id,x] of Object.entries(vivo.presenceState())) enLinea.set(id,x.at(-1).estado);
      if(vista==="amigos") pintarLista();
    })
    .on("postgres_changes",{event:"INSERT",schema:"public",table:"messages"},p=>llega(p.new))
    .on("postgres_changes",{event:"UPDATE",schema:"public",table:"messages"},p=>{ if(mensajes.has(p.new.id)) pintarMensaje(p.new); })
    .on("postgres_changes",{event:"DELETE",schema:"public",table:"messages"},p=>quitar(p.old.id))
    .on("postgres_changes",{event:"*",schema:"public",table:"friendships"},()=>{ if(vista==="amigos") pintarLista(); })
    .subscribe(s=>{ if(s==="SUBSCRIBED") anunciar(); });
  const cambios=db.channel("servidores");
  for(const table of ["channels","categories","members","roles","member_roles","channel_roles"])
    cambios.on("postgres_changes",{event:"*",schema:"public",table},refrescar);
  cambios.subscribe();
  pintarRail(); pintarLista();
}
// Vuelve a leer permisos, canales y miembros cuando algo cambia
function refrescar(){
  clearTimeout(refresco);
  refresco=setTimeout(async()=>{
    pintarRail(); pintarLista();
    const id=canal; if(!id) return;
    const r=await db.from("channels").select().eq("id",id).maybeSingle();
    if(!r.error && !r.data) return cerrarChat();
    await srv.alAbrir(id); if(id===canal) repintar();
  },300);
}
async function llega(m){
  if(m.channel_id===canal){ await cargarPerfiles([m.user_id]); pintarMensaje(m,true); }
  else if(m.user_id!==yo.id){ sinLeer.set(m.channel_id,(sinLeer.get(m.channel_id)||0)+1); pintarLista(); }
  if(m.user_id!==yo.id && document.hidden && window.Notification?.permission==="granted"){
    await cargarPerfiles([m.user_id]);
    try{ new Notification(nombre(perfiles.get(m.user_id)),{body:m.content||"📎 Archivo"}); }catch{}
  }
}

/* ---------- barras laterales ---------- */
async function pintarRail(){
  const servers = ok(await db.from("servers").select().order("name"));
  $("#rail").replaceChildren(
    boton("👥",()=>{vista="amigos";pintarLista()}),
    ...servers.map(s=>{
      const icono=srv.icono(s), b=boton(icono?"":s.name.slice(0,2).toUpperCase(),()=>{vista=s;pintarLista()});
      if(icono) b.style.background=`url("${icono}") center/cover`;
      b.title=s.name; return b;}),
    boton("＋",dialogoServidor), boton("🎨",dialogoTema),
    boton("🔔",async()=>{ const p=await window.Notification?.requestPermission(); avisar(p==="granted"?"Avisos activados (con la app abierta)":"Avisos no permitidos en este navegador"); }));
}
async function pintarLista(){
  const actual=vista, mio=++turno, nodos=[];
  const elegir=(id,titulo,cls,...hijos)=>{
    const b=el("button",{type:"button",className:cls+(canal===id?" activo":""),onclick:()=>abrir(id,titulo)},...hijos);
    if(sinLeer.get(id)) b.append(el("span",{className:"globo",textContent:sinLeer.get(id)}));
    return b;
  };
  if(actual==="amigos"){
    const f = ok(await db.from("friendships").select());
    const otro = x => x.requester===yo.id ? x.addressee : x.requester;
    await cargarPerfiles(f.map(otro),true);
    nodos.push(el("h3",{textContent:"Amigos"}), boton("➕ Añadir amigo",anadirAmigo,""));
    for(const x of f){
      const p=perfiles.get(otro(x));
      if(x.accepted){
        const n=el("span",{textContent:nombre(p)}); n.style.color=p.color;
        const b=el("button",{type:"button",className:"sec persona",title:p.bio},avatar(p,true),n);
        const dm=x.dm||(x.dm=ok(await db.rpc("open_dm",{friend:p.id})));
        b.onclick=()=>abrir(dm,"@"+nombre(p)); if(canal===dm) b.classList.add("activo");
        if(sinLeer.get(dm)) b.append(el("span",{className:"globo",textContent:sinLeer.get(dm)}));
        b.firstChild.onclick=e=>{e.stopPropagation();verPerfil(p.id)};
        nodos.push(b);
      } else if(x.addressee===yo.id){
        nodos.push(el("div",{className:"fila"},
          boton("✔ "+nombre(p), async()=>{ok(await db.from("friendships").update({accepted:true}).eq("id",x.id));pintarLista()}),
          boton("✖", async()=>{ok(await db.from("friendships").delete().eq("id",x.id));pintarLista()})));
      } else nodos.push(el("small",{textContent:"Pendiente: "+p.username}));
    }
  } else {
    const s=await srv.lista(actual.id,elegir);
    if(!s){ if(actual===vista){ vista="amigos"; cerrarChat(); pintarRail(); pintarLista(); } return; }
    nodos.push(...s);
  }
  const n=el("b",{textContent:nombre(yo)}); n.style.color=yo.color;
  const mia=el("div",{className:"yo",onclick:editarPerfil,title:"Editar perfil"},avatar(yo),el("div",{},n,el("small",{textContent:"⚙ "+(ESTADOS[yo.status]||"Perfil")})));
  if(mio===turno) $("#lista").replaceChildren(...nodos,mia);
}
async function anadirAmigo(){
  const n=(await pedir("Usuario de tu amigo","",20))?.toLowerCase(); if(!n) return;
  const p=ok(await db.from("profiles").select().eq("username",n).maybeSingle());
  if(!p || p.id===yo.id) return avisar("No encontrado");
  const r=await db.from("friendships").insert({requester:yo.id,addressee:p.id});
  if(r.error) return avisar(r.error.code==="23505"?"Ya existe una solicitud":r.error.message);
  pintarLista();
}
function dialogoServidor(){
  dialogo("Servidores",
    boton("Crear servidor",async()=>{const n=await pedir("Nombre del servidor"); if(n){ok(await db.rpc("create_server",{n}));pintarRail()}},""),
    boton("Unirme con código",async()=>{const code=await pedir("Código de invitación"); if(code){ok(await db.rpc("join_server",{code}));pintarRail()}}));
}

/* ---------- chat ---------- */
function cerrarChat(){
  canal=null; srv?.cerrar(); mensajes.clear(); $("#mensajes").replaceChildren(); $("#titulo").textContent="Elige un chat"; $("#texto").disabled=true;
  pendientes=[]; pintarPendientes(); if(sala) db.removeChannel(sala); sala=null; $("#escribiendo").textContent="";
}
async function abrir(id,titulo){
  if(canal!==id){ cerrarChat(); canal=id;
    let reloj;
    sala=db.channel("sala:"+id).on("broadcast",{event:"escribe"},({payload})=>{
      $("#escribiendo").textContent=payload.n+" está escribiendo…";
      clearTimeout(reloj); reloj=setTimeout(()=>$("#escribiendo").textContent="",2500);
    }).subscribe();
  }
  sinLeer.delete(id); $("#titulo").textContent=titulo; $("#texto").disabled=false; $("#app").classList.remove("abierto");
  pintarLista();
  await srv.alAbrir(id);
  const m = ok(await db.from("messages").select().eq("channel_id",id).order("id",{ascending:false}).limit(100)).reverse();
  await cargarPerfiles(m.map(x=>x.user_id),true);
  if(canal!==id) return;
  m.forEach(x=>pintarMensaje(x)); abajo();
}
const abajo = () => { $("#mensajes").scrollTop=$("#mensajes").scrollHeight; };
const repintar = () => [...mensajes.values()].forEach(m=>pintarMensaje(m));
function quitar(id){ mensajes.delete(id); document.getElementById("m"+id)?.remove(); }
function conEnlaces(t){
  return t.split(/(https?:\/\/[^\s]+)/g).map((x,i)=>i%2?el("a",{href:x,textContent:x,target:"_blank",rel:"noopener noreferrer"}):x);
}
function adjunto(m){
  const caja=el("div",{});
  const tipo=(m.file_type||"").split("/")[0];
  db.storage.from("archivos").createSignedUrl(m.file_path,3600,["image","video","audio"].includes(tipo)?{}:{download:m.file_name}).then(({data})=>{
    if(!data){ caja.textContent="Archivo no disponible"; return; }
    const src=data.signedUrl, pegado=$("#mensajes").scrollHeight-$("#mensajes").scrollTop-$("#mensajes").clientHeight<80;
    const cargado=()=>{ if(pegado) abajo(); };
    if(tipo==="image") caja.append(el("img",{src,alt:m.file_name,onload:cargado,onclick:()=>window.open(src,"_blank","noopener")}));
    else if(tipo==="video") caja.append(el("video",{src,controls:true,preload:"metadata",onloadedmetadata:cargado}));
    else if(tipo==="audio") caja.append(el("audio",{src,controls:true,preload:"metadata"}));
    else caja.append(el("a",{href:src,textContent:`📄 ${m.file_name} (${Math.ceil(m.file_size/1024)} KB)`}));
  });
  return caja;
}
function pintarMensaje(m,nuevo){
  const viejo=document.getElementById("m"+m.id);
  if(viejo && nuevo) return;
  mensajes.set(m.id,m);
  const p=perfiles.get(m.user_id), mio=m.user_id===yo.id;
  const fecha=new Date(m.created_at).toLocaleString([],{day:"2-digit",month:"2-digit",hour:"2-digit",minute:"2-digit"});
  const quien=el("small",{textContent:`${nombre(p)} · ${fecha}${m.edited_at?" · editado":""}`}); quien.style.color=srv.color(m.user_id)||p.color;
  if(m.pinned) quien.append(" 📌");
  const acciones=[];
  if(srv.modera()) acciones.push(boton("📌",async()=>{ ok(await db.rpc("pin_message",{m:m.id,v:!m.pinned})); pintarMensaje({...m,pinned:!m.pinned}); },""));
  if(mio) acciones.push(
    boton("✏️",async()=>{ const t=await pedir("Editar mensaje",m.content,2000); if(t) pintarMensaje(ok(await db.from("messages").update({content:t,edited_at:new Date().toISOString()}).eq("id",m.id).select().single())); },""));
  if(mio||srv.modera()) acciones.push(boton("🗑️",async()=>{ ok(await db.from("messages").delete().eq("id",m.id)); if(m.file_path) await db.storage.from("archivos").remove([m.file_path]); quitar(m.id); },""));
  if(acciones.length) quien.append(el("span",{className:"acciones"},...acciones));
  const a=avatar(p); a.onclick=()=>verPerfil(p.id);
  const cuerpo=el("div",{className:"cuerpo"},quien,el("div",{},...conEnlaces(m.content)));
  if(m.file_path) cuerpo.append(viejo?.querySelector(".cuerpo>div:nth-of-type(2)")||adjunto(m));
  const li=el("li",{id:"m"+m.id,className:mio?"mio":""},a,cuerpo);
  if(viejo) viejo.replaceWith(li);
  else { $("#mensajes").append(li); if(nuevo) abajo(); }
}

/* ---------- enviar y adjuntar ---------- */
function anadir(archivos){
  if(!canal) return avisar("Abre un chat primero");
  for(const f of archivos){
    if(f.size>MAX) avisar(f.name+" supera los 50 MB");
    else if(pendientes.length<10) pendientes.push(f);
  }
  pintarPendientes();
}
function pintarPendientes(){
  $("#pendientes").replaceChildren(...pendientes.map((f,i)=>boton(`✖ ${f.name}`,()=>{pendientes.splice(i,1);pintarPendientes()})));
}
let enviando=false;
$("#enviar").onsubmit=async e=>{
  e.preventDefault();
  const texto=$("#texto").value.trim(), destino=canal, cola=[...pendientes];
  if(enviando || !destino || (!texto && !cola.length)) return;
  enviando=true; $("#escribiendo").textContent=cola.length?"Enviando…":"";
  $("#texto").value=""; crecer(); pendientes=[]; pintarPendientes();
  let i=0;
  try{
    do{
      const f=cola[i], fila={channel_id:destino,content:i===0?texto:""};
      if(f){
        const ext=(f.name.split(".").pop()||"bin").replace(/[^a-z0-9]/gi,"").slice(0,8);
        const ruta=`${destino}/${yo.id}/${crypto.randomUUID()}.${ext}`;
        const s=await db.storage.from("archivos").upload(ruta,f,{contentType:f.type||"application/octet-stream"});
        if(s.error) throw s.error;
        Object.assign(fila,{file_path:ruta,file_name:f.name.slice(-200),file_type:(f.type||"").slice(0,100),file_size:f.size});
      }
      const r=await db.from("messages").insert(fila).select().single(); if(r.error) throw r.error;
      if(destino===canal) pintarMensaje(r.data,true);
    } while(++i<cola.length);
  }catch(x){
    if(destino===canal){ if(i===0) $("#texto").value=texto; pendientes=cola.slice(i); pintarPendientes(); }
    avisar("No se pudo enviar: "+x.message);
  }
  enviando=false; $("#escribiendo").textContent="";
};
function crecer(){ const t=$("#texto"); t.style.height="auto"; t.style.height=t.scrollHeight+2+"px"; }
let ultimo=0;
$("#texto").oninput=()=>{
  crecer();
  if(sala && yo.status!=="invisible" && Date.now()-ultimo>1500){ ultimo=Date.now(); sala.send({type:"broadcast",event:"escribe",payload:{n:nombre(yo)}}); }
};
$("#texto").onkeydown=e=>{ if(e.key==="Enter" && !e.shiftKey && !matchMedia("(pointer:coarse)").matches){ e.preventDefault(); $("#enviar").requestSubmit(); } };
$("#texto").onpaste=e=>{ if(e.clipboardData.files.length){ e.preventDefault(); anadir(e.clipboardData.files); } };
$("#adjuntar").onclick=()=>$("#archivo").click();
$("#archivo").onchange=e=>{ anadir(e.target.files); e.target.value=""; };
const zona=$("main");
zona.ondragover=e=>{ e.preventDefault(); $("#mensajes").classList.add("soltar"); };
zona.ondragleave=()=>$("#mensajes").classList.remove("soltar");
zona.ondrop=e=>{ e.preventDefault(); zona.ondragleave(); anadir(e.dataTransfer.files); };
$("#captura").onclick=async()=>{
  if(!canal) return avisar("Abre un chat primero");
  let flujo;
  try{
    flujo=await navigator.mediaDevices.getDisplayMedia({video:true});
    const v=el("video",{srcObject:flujo,muted:true}); await v.play();
    await new Promise(r=>setTimeout(r,300));
    const c=el("canvas",{width:v.videoWidth,height:v.videoHeight}); c.getContext("2d").drawImage(v,0,0);
    const blob=await new Promise(r=>c.toBlob(r,"image/png"));
    anadir([new File([blob],"captura.png",{type:"image/png"})]);
  }catch(x){ if(x.name!=="NotAllowedError") avisar("Tu dispositivo no permite capturar aquí. Adjunta la captura con 📎."); }
  flujo?.getTracks().forEach(t=>t.stop());
};
$("#voz").onclick=async()=>{
  if(grabadora) return grabadora.stop();
  if(!canal) return avisar("Abre un chat primero");
  try{
    const flujo=await navigator.mediaDevices.getUserMedia({audio:true}), trozos=[];
    grabadora=new MediaRecorder(flujo);
    grabadora.ondataavailable=e=>trozos.push(e.data);
    grabadora.onstop=()=>{
      const tipo=grabadora.mimeType.split(";")[0];
      flujo.getTracks().forEach(t=>t.stop()); grabadora=null; $("#voz").classList.remove("grabando");
      anadir([new File(trozos,"nota-de-voz."+(tipo.includes("mp4")?"m4a":"webm"),{type:tipo})]);
    };
    grabadora.start(); $("#voz").classList.add("grabando");
  }catch{ avisar("No se pudo usar el micrófono"); }
};
$("#emojis").append(..."😀 😂 🤣 😍 😎 🤔 😭 😡 👍 👎 👏 🙏 🔥 💀 🎮 🏆 ❤️ 🎉 👀 💯 🚀 🤝 😴 🫡".split(" ").map(x=>boton(x,()=>{ const t=$("#texto"); if(t.disabled) return; t.setRangeText(x,t.selectionStart,t.selectionEnd,"end"); t.focus(); },"")));
$("#cara").onclick=()=>{ $("#emojis").hidden=!$("#emojis").hidden; };
$("#menu").onclick=()=>$("#app").classList.toggle("abierto");

/* ---------- temas ---------- */
function dialogoTema(){
  const cambiar=(k,v)=>guardarTema({...tema,[k]:v});
  const rapidos=el("div",{className:"colores"},...LISTOS.map(t=>boton(t.nombre,()=>{guardarTema(t);dialogoTema()})));
  const efecto=el("select",{onchange:e=>cambiar("efecto",e.target.value)},...EFECTOS.map(f=>el("option",{textContent:f,selected:f===tema.efecto})));
  const colores=el("div",{className:"colores"},...COLORES.map(c=>el("label",{},c,el("input",{type:"color",value:tema[c],oninput:e=>cambiar(c,e.target.value)}))));
  const radio=el("input",{type:"range",min:0,max:24,value:tema.radio,oninput:e=>cambiar("radio",+e.target.value)});
  const fuente=el("select",{onchange:e=>cambiar("fuente",e.target.value)},...Object.keys(FUENTES).map(f=>el("option",{textContent:f,selected:f===tema.fuente})));
  const compacto=el("input",{type:"checkbox",checked:tema.compacto,onchange:e=>cambiar("compacto",e.target.checked)});
  const archivo=el("input",{type:"file",accept:".tema,application/json",onchange:async e=>{
    const f=e.target.files[0]; if(!f) return;
    try{ if(f.size>20000) throw new Error("Tema demasiado grande"); guardarTema(JSON.parse(await f.text())); $("#dlg").close(); }catch(x){avisar(x.message)}
  }});
  const imagen=el("input",{type:"file",accept:"image/*",onchange:e=>{
    const f=e.target.files[0]; if(!f) return;
    if(f.size>2e6) return avisar("Máximo 2 MB");
    const r=new FileReader(); r.onload=()=>{ponerImagen(r.result); try{localStorage.setItem("imagen",r.result)}catch{avisar("No se pudo guardar la imagen")}}; r.readAsDataURL(f);
  }});
  dialogo("Temas", rapidos, el("label",{},"Efecto",efecto), colores, el("label",{},"Redondez",radio), el("label",{},"Fuente",fuente), el("label",{},"Modo compacto",compacto),
    el("label",{},"Instalar un .tema",archivo), el("label",{},"Imagen de fondo (solo tú la ves)",imagen),
    boton("Exportar mi tema",async()=>{
      const n=await pedir("Nombre del tema",tema.nombre,30); if(!n) return; cambiar("nombre",n);
      el("a",{href:URL.createObjectURL(new Blob([JSON.stringify(tema,null,2)],{type:"application/json"})),download:(n.replace(/[^\p{L}\p{N} _-]/gu,"")||"tema")+".tema"}).click();
    },""),
    boton("Restaurar original",()=>{guardarTema(BASE);ponerImagen(null);try{localStorage.removeItem("imagen")}catch{};$("#dlg").close()}));
}
entrar();
}
if("serviceWorker" in navigator && location.protocol.startsWith("http")) navigator.serviceWorker.register("sw.js");
