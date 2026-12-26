const $ = s => document.querySelector(s);
// Todo el texto de usuarios se inserta como texto, nunca como HTML (evita inyecciones)
function el(tag, props={}, ...hijos){ const e=Object.assign(document.createElement(tag),props); e.append(...hijos); return e; }
const boton = (txt, fn, cls="sec") => el("button",{type:"button",textContent:txt,className:cls,onclick:fn});

if(!window.supabase || CONFIG.url.includes("SU-PROYECTO")){
  $("#login").hidden=false;
  $("#aviso").textContent = window.supabase ? "Falta configurar config.js (ver LEEME.md)" : "Sin conexión";
  $("#login").onsubmit = e=>e.preventDefault();
} else iniciar();

function iniciar(){
const db = supabase.createClient(CONFIG.url, CONFIG.key);
let yo, canal=null, vista="amigos", perfiles=new Map();
const ok = r => { if(r.error){ alert(r.error.message); throw r.error; } return r.data; };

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

async function entrar(){
  const {data:{session}} = await db.auth.getSession();
  if(!session){ $("#login").hidden=false; return; }
  yo = ok(await db.from("profiles").select().eq("id",session.user.id).single());
  perfiles.set(yo.id,yo);
  $("#login").hidden=true; $("#app").hidden=false; $("#app").classList.add("abierto");
  db.channel("vivo")
    .on("postgres_changes",{event:"INSERT",schema:"public",table:"messages"}, async p=>{
      if(p.new.channel_id===canal){ await cargarPerfiles([p.new.user_id]); pintarMensaje(p.new); }
    })
    .on("postgres_changes",{event:"*",schema:"public",table:"friendships"}, ()=>{ if(vista==="amigos") pintarLista(); })
    .subscribe();
  pintarRail(); pintarLista();
}

async function cargarPerfiles(ids){
  const faltan=[...new Set(ids)].filter(i=>!perfiles.has(i));
  if(faltan.length) ok(await db.from("profiles").select().in("id",faltan)).forEach(p=>perfiles.set(p.id,p));
}

async function pintarRail(){
  const servers = ok(await db.from("servers").select().order("name"));
  $("#rail").replaceChildren(
    boton("👥",()=>{vista="amigos";pintarLista()}),
    ...servers.map(s=>{const b=boton(s.name.slice(0,2).toUpperCase(),()=>{vista=s;pintarLista()}); b.title=s.name; return b;}),
    boton("＋",dialogoServidor), boton("🎨",dialogoTema), boton("⚙",dialogoPerfil));
}

async function pintarLista(){
  const actual=vista, nodos=[];
  if(actual==="amigos"){
    const f = ok(await db.from("friendships").select());
    const otro = x => x.requester===yo.id ? x.addressee : x.requester;
    await cargarPerfiles(f.map(otro));
    nodos.push(el("h3",{textContent:"Tú: "+yo.username}), boton("➕ Añadir amigo",anadirAmigo,""));
    for(const x of f){
      const p=perfiles.get(otro(x));
      if(x.accepted){
        const b=boton("● "+p.username, async()=>abrir(ok(await db.rpc("open_dm",{friend:p.id})),"@"+p.username,b));
        b.style.color=p.color; b.title=p.bio; nodos.push(b);
      } else if(x.addressee===yo.id){
        nodos.push(el("div",{className:"fila"},
          boton("✔ "+p.username, async()=>{ok(await db.from("friendships").update({accepted:true}).eq("id",x.id));pintarLista()}),
          boton("✖", async()=>{ok(await db.from("friendships").delete().eq("id",x.id));pintarLista()})));
      } else nodos.push(el("small",{textContent:"Pendiente: "+p.username}));
    }
  } else {
    const ch = ok(await db.from("channels").select().eq("server_id",actual.id).order("name"));
    nodos.push(el("h3",{textContent:actual.name}),
      boton("🔗 Copiar invitación",()=>prompt("Comparte este código:",actual.invite)));
    for(const c of ch){ const b=boton("# "+c.name,()=>abrir(c.id,"# "+c.name,b)); nodos.push(b); }
    if(actual.owner===yo.id) nodos.push(boton("＋ Canal",async()=>{
      const name=prompt("Nombre del canal")?.trim(); if(!name) return;
      ok(await db.from("channels").insert({server_id:actual.id,name})); pintarLista();
    },""));
  }
  if(actual===vista) $("#lista").replaceChildren(...nodos);
}

async function anadirAmigo(){
  const n=prompt("Nombre de usuario de tu amigo")?.trim().toLowerCase(); if(!n) return;
  const p=ok(await db.from("profiles").select().eq("username",n).maybeSingle());
  if(!p || p.id===yo.id) return alert("No encontrado");
  const r=await db.from("friendships").insert({requester:yo.id,addressee:p.id});
  if(r.error) return alert(r.error.code==="23505"?"Ya existe una solicitud":r.error.message);
  pintarLista();
}

async function abrir(id,titulo,b){
  canal=id;
  document.querySelectorAll("#lista .activo").forEach(x=>x.classList.remove("activo")); b.classList.add("activo");
  $("#titulo").textContent=titulo; $("#texto").disabled=false; $("#app").classList.remove("abierto");
  const m = ok(await db.from("messages").select().eq("channel_id",id).order("id",{ascending:false}).limit(100)).reverse();
  await cargarPerfiles(m.map(x=>x.user_id));
  if(canal!==id) return;
  $("#mensajes").replaceChildren(); m.forEach(pintarMensaje);
}

function pintarMensaje(m){
  if(document.getElementById("m"+m.id)) return;
  const p=perfiles.get(m.user_id);
  const hora=new Date(m.created_at).toLocaleTimeString([],{hour:"2-digit",minute:"2-digit"});
  const quien=el("small",{textContent:`${p.username} · ${hora}`}); quien.style.color=p.color;
  const li=el("li",{id:"m"+m.id,className:m.user_id===yo.id?"mio":""},quien,m.content);
  $("#mensajes").append(li); li.scrollIntoView({block:"end"});
}

$("#enviar").onsubmit=async e=>{
  e.preventDefault();
  const content=$("#texto").value.trim(); if(!content||!canal) return;
  $("#texto").value="";
  const r=await db.from("messages").insert({channel_id:canal,content}).select().single();
  if(r.error){ $("#texto").value=content; return alert(r.error.message); }
  if(r.data.channel_id===canal) pintarMensaje(r.data);
};
$("#menu").onclick=()=>$("#app").classList.toggle("abierto");

function dialogo(titulo,...nodos){
  $("#dlg").replaceChildren(el("form",{method:"dialog"},el("h2",{textContent:titulo}),...nodos,boton("Cerrar",()=>$("#dlg").close())));
  $("#dlg").showModal();
}
function dialogoServidor(){
  const hecho=async()=>{$("#dlg").close(); await pintarRail();};
  dialogo("Servidores",
    boton("Crear servidor",async()=>{const n=prompt("Nombre")?.trim(); if(n){ok(await db.rpc("create_server",{n}));hecho()}},""),
    boton("Unirme con código",async()=>{const code=prompt("Código")?.trim(); if(code){ok(await db.rpc("join_server",{code}));hecho()}}));
}
function dialogoPerfil(){
  const color=el("input",{type:"color",value:yo.color}), bio=el("input",{value:yo.bio,maxLength:80});
  dialogo("Tu perfil", el("label",{},"Color de tu nombre",color), el("label",{},"Estado",bio),
    boton("Guardar",async()=>{ok(await db.from("profiles").update({color:color.value,bio:bio.value}).eq("id",yo.id));yo.color=color.value;yo.bio=bio.value;$("#dlg").close()},""),
    boton("Cerrar sesión",async()=>{await db.auth.signOut();location.reload()}));
}
function dialogoTema(){
  const cambiar=(k,v)=>guardarTema({...tema,[k]:v});
  const colores=el("div",{className:"colores"},...COLORES.map(c=>el("label",{},c,el("input",{type:"color",value:tema[c],oninput:e=>cambiar(c,e.target.value)}))));
  const radio=el("input",{type:"range",min:0,max:24,value:tema.radio,oninput:e=>cambiar("radio",+e.target.value)});
  const fuente=el("select",{onchange:e=>cambiar("fuente",e.target.value)},...Object.keys(FUENTES).map(f=>el("option",{textContent:f,selected:f===tema.fuente})));
  const compacto=el("input",{type:"checkbox",checked:tema.compacto,onchange:e=>cambiar("compacto",e.target.checked)});
  const archivo=el("input",{type:"file",accept:".tema,application/json",onchange:async e=>{
    const f=e.target.files[0]; if(!f) return;
    try{ if(f.size>20000) throw new Error("Tema demasiado grande"); guardarTema(JSON.parse(await f.text())); $("#dlg").close(); }catch(x){alert(x.message)}
  }});
  const imagen=el("input",{type:"file",accept:"image/*",onchange:e=>{
    const f=e.target.files[0]; if(!f) return;
    if(f.size>2e6) return alert("Máximo 2 MB");
    const r=new FileReader(); r.onload=()=>{ponerImagen(r.result); try{localStorage.setItem("imagen",r.result)}catch{alert("No se pudo guardar la imagen")}}; r.readAsDataURL(f);
  }});
  dialogo("Temas", colores, el("label",{},"Redondez",radio), el("label",{},"Fuente",fuente), el("label",{},"Modo compacto",compacto),
    el("label",{},"Instalar un .tema",archivo), el("label",{},"Imagen de fondo (solo tú la ves)",imagen),
    boton("Exportar mi tema",()=>{
      const n=prompt("Nombre del tema",tema.nombre); if(!n) return; cambiar("nombre",n);
      const a=el("a",{href:URL.createObjectURL(new Blob([JSON.stringify(tema,null,2)],{type:"application/json"})),download:n.replace(/[^\p{L}\p{N} _-]/gu,"")+".tema"}); a.click();
    },""),
    boton("Restaurar original",()=>{guardarTema(BASE);ponerImagen(null);try{localStorage.removeItem("imagen")}catch{};$("#dlg").close()}));
}
entrar();
}
if("serviceWorker" in navigator && location.protocol.startsWith("http")) navigator.serviceWorker.register("sw.js");
