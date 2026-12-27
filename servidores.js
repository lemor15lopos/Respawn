// Todo lo relacionado con servidores: canales, categorías, roles, miembros y ajustes.
// Los permisos se comprueban de verdad en la base de datos; aquí solo se ocultan botones.
const PERMISOS = {p_server:"Gestionar servidor",p_channels:"Gestionar canales",p_roles:"Gestionar roles",p_messages:"Borrar y fijar mensajes",p_kick:"Expulsar",p_ban:"Banear"};

function Servidores(app){
const {db,ok,ventana,dialogo,pedir,avisar,confirmar:preguntar,avatar,nombre,perfiles,cargarPerfiles,publica}=app;
let abierto=null; // datos del servidor del canal abierto
const plegadas=new Set(guardado.leer("plegadas",[]));
const recientes=new Map(); // servidor -> {en,p}: evita pedir lo mismo varias veces seguidas
function reciente(id){
  const r=recientes.get(id); if(r && Date.now()-r.en<30000) return r.p;
  const p=cargar(id); recientes.set(id,{en:Date.now(),p}); p.catch(()=>recientes.delete(id)); return p;
}

async function cargar(id){
  const [s,roles,miembros,mr,cats,canales]=(await Promise.all([
    db.from("servers").select().eq("id",id).single(),
    db.from("roles").select().eq("server_id",id).order("position",{ascending:false}),
    db.from("members").select().eq("server_id",id),
    db.from("member_roles").select().eq("server_id",id),
    db.from("categories").select().eq("server_id",id).order("position"),
    db.from("channels").select().eq("server_id",id).order("position")])).map(ok);
  const cr=canales.length?ok(await db.from("channel_roles").select().in("channel_id",canales.map(c=>c.id))):[];
  await cargarPerfiles(miembros.map(m=>m.user_id),true);
  const d={s,roles,miembros,mr,cats,canales,cr,yo:app.yo().id};
  d.rolesDe=u=>roles.filter(r=>mr.some(x=>x.user_id===u&&x.role_id===r.id));
  d.rango=u=>s.owner===u?1e6:Math.max(0,...d.rolesDe(u).map(r=>r.position));
  d.puede=p=>s.owner===d.yo||d.rolesDe(d.yo).some(r=>r["p_"+p]);
  return d;
}
const campo=(t,n)=>el("label",{},t,n);
const entrada=(value,max)=>el("input",{value,maxLength:max});
const casilla=(t,marcada,fn,detalle="")=>interruptor(t,detalle,marcada,e=>fn(e.target.checked,e.target));
const secciones=d=>[["General","ajustes","Nombre, icono e invitaciones"],...(d.puede("channels")?[["Canales","almohadilla","Pulsa en uno para cambiarlo"]]:[]),...(d.puede("roles")?[["Roles","escudo","Quién puede hacer qué"]]:[]),["Miembros","amigos","La gente del servidor"],
  ...(d.puede("server")?[["Bots","bot","Haz los tuyos, sin saber programar"]]:[]),...(d.puede("ban")?[["Baneados","prohibido","Quién no puede volver a entrar"]]:[])].map(x=>[...x,()=>ajustes(d.s.id,x[0])]);
const dentro=(d,seccion,titulo,...nodos)=>ventana(d.s.name,secciones(d),seccion,nodos,{dentro:titulo});
const confirmar=(texto,fn)=>preguntar("¿Seguro?",texto,"Sí, continuar",fn);

/* ---------- lista de canales ---------- */
function cartel(d){
  const cara=el("span",{className:"placa grande",textContent:d.s.icon_path?"":d.s.name.slice(0,2).toUpperCase()}), n=d.miembros.length, en=d.miembros.filter(m=>app.enLinea.has(m.user_id)).length;
  if(d.s.icon_path) cara.style.backgroundImage=`url("${publica(d.s.icon_path)}")`;
  return el("div",{className:"cartel"},cara,el("div",{className:"cartel-texto"},el("h2",{className:"corto",textContent:d.s.name}),el("small",{textContent:`${en} en línea de ${n}`})),
    botonIcono("invitar","Invitar a gente",()=>app.invitar(d.s)),
    botonIcono("ajustes","Ajustes del servidor",()=>ajustes(d.s.id)));
}
async function lista(id,elegir){
  let d;
  try{ d=await reciente(id); }catch{ return null; }
  const nodos=[cartel(d)];
  const canal=c=>{
    const voz=esVoz(c), n=sinVoz(c.name), b=elegir(c.id,n,"sec canal",icono(voz?"voz":c.private?"candado":c.readonly?"altavoz":"almohadilla"),el("span",{className:"corto",textContent:n}));
    if(voz){ b.onclick=()=>app.entrarVoz(c.id); b.title="Entrar a hablar"; }
    const dentro=app.quienHabla(c.id).map(u=>perfiles.get(u)).filter(Boolean);
    return [b,...dentro.map(p=>el("div",{className:"en-voz"},avatar(p),el("span",{className:"corto",textContent:nombre(p)})))];
  };
  nodos.push(...d.canales.filter(c=>!c.category_id).flatMap(canal));
  for(const k of d.cats){
    const cerrada=plegadas.has(k.id);
    nodos.push(boton((cerrada?"▸ ":"▾ ")+k.name,()=>{ cerrada?plegadas.delete(k.id):plegadas.add(k.id); guardado.poner("plegadas",[...plegadas]); app.refrescar(); },"categoria"));
    if(!cerrada) nodos.push(...d.canales.filter(c=>c.category_id===k.id).flatMap(canal));
  }
  if(d.puede("channels")) nodos.push(boton("+ Canal o categoría",()=>dialogo("Crear",
    boton("Canal de texto",()=>nuevoCanal(d),""), boton("Canal de voz",()=>nuevoCanal(d,true),""), boton("Categoría",()=>nuevaCategoria(d)))));
  return nodos;
}
async function nuevoCanal(d,voz){
  let n=await pedir(voz?"Nombre del canal de voz":"Nombre del canal","",voz?27:30); if(!n) return;
  if(voz) n=VOZ+" "+n;
  ok(await db.from("channels").insert({server_id:d.s.id,name:n,position:d.canales.length})); app.refrescar();
}
async function nuevaCategoria(d){
  const n=await pedir("Nombre de la categoría","",30); if(!n) return;
  ok(await db.from("categories").insert({server_id:d.s.id,name:n,position:d.cats.length})); app.refrescar();
}

/* ---------- canal abierto ---------- */
async function alAbrir(id){
  const r=await db.from("channels").select().eq("id",id).maybeSingle();
  const c=r.data;
  const d=c?.server_id ? await reciente(c.server_id) : null;
  if(app.canal()!==id) return;
  abierto=d;
  const amigo=!c || c.server_id || await app.esAmigo(c.dm_a===app.yo().id?c.dm_b:c.dm_a).catch(()=>true);
  if(app.canal()!==id) return;
  const puedeEscribir=amigo && (!c?.readonly || !!d?.puede("messages"));
  $("#texto").disabled=!puedeEscribir;
  $("#texto").placeholder=puedeEscribir?"Mensaje…":amigo?"Canal de solo lectura":"Ya no sois amigos: no podéis escribiros";
  $("#tema-canal").textContent=c?.topic||"";
  $("#ver-miembros").hidden=!d; $("#ver-fijados").hidden=!d;
  $("#miembros").hidden=!d || !matchMedia("(min-width:1000px)").matches || guardado.leer("miembros",true)===false;
  pintarMiembros();
}
function cerrar(){
  abierto=null; $("#tema-canal").textContent=""; $("#ver-miembros").hidden=true; $("#ver-fijados").hidden=true;
  $("#miembros").hidden=true; $("#texto").placeholder="Mensaje…";
}
function fichaMiembro(d,u){
  const p=perfiles.get(u), r=d.rolesDe(u)[0], n=el("span",{className:"corto",textContent:nombre(p)+(d.s.owner===u?" 👑":"")});
  n.style.color=r?.color||p?.color;
  return el("button",{type:"button",className:"sec persona"+(app.enLinea.has(u)||u===d.yo?"":" fuera"),onclick:()=>miembro(d.s.id,u)},avatar(p,true),n);
}
function pintarMiembros(){
  const caja=$("#miembros"), d=abierto;
  if(!d) return caja.hidden=true;
  const hechos=new Set(), nodos=[];
  for(const r of [...d.roles,null]){
    const grupo=d.miembros.filter(m=>!hechos.has(m.user_id)&&(!r||d.mr.some(x=>x.user_id===m.user_id&&x.role_id===r.id)));
    if(!grupo.length) continue;
    grupo.sort((a,b)=>(app.enLinea.has(b.user_id)-app.enLinea.has(a.user_id))||nombre(perfiles.get(a.user_id)).localeCompare(nombre(perfiles.get(b.user_id))));
    nodos.push(el("h3",{textContent:`${r?r.name:"Miembros"} — ${grupo.length}`}));
    for(const m of grupo){ hechos.add(m.user_id); nodos.push(fichaMiembro(d,m.user_id)); }
  }
  caja.replaceChildren(...nodos);
}
async function miembro(sid,u){
  const d=await cargar(sid), p=perfiles.get(u);
  if(!p || !d.miembros.some(m=>m.user_id===u)) return app.verPerfil(u);
  const debajo=d.rango(u)<d.rango(d.yo);
  const nodos=[app.portada(p),avatar(p,true),el("div",{className:"ficha-perfil"},el("h3",{textContent:nombre(p)}),el("small",{textContent:"@"+p.username}),...(p.bio?[el("p",{textContent:p.bio})]:[])),...(u===d.yo?[]:await app.accionesPerfil(u))];
  for(const r of d.roles){
    const puede=d.puede("roles") && r.position<d.rango(d.yo);
    const tiene=d.rolesDe(u).includes(r);
    if(!puede && !tiene) continue;
    const c=casilla(r.name,tiene,async v=>{
      ok(v ? await db.from("member_roles").insert({server_id:sid,user_id:u,role_id:r.id})
           : await db.from("member_roles").delete().eq("user_id",u).eq("role_id",r.id));
      app.refrescar();
    });
    c.style.color=r.color; c.querySelector("input").disabled=!puede; nodos.push(c);
  }
  const fuera=()=>{ $("#dlg").close(); app.refrescar(); };
  if(u!==d.yo && debajo && d.puede("kick")) nodos.push(boton("Expulsar",()=>confirmar("Podrá volver con una invitación.",async()=>{
    ok(await db.from("members").delete().eq("server_id",sid).eq("user_id",u)); fuera(); })));
  if(u!==d.yo && debajo && d.puede("ban")) nodos.push(boton("Banear",()=>confirmar("No podrá volver a entrar.",async()=>{
    ok(await db.rpc("ban_member",{s:sid,u})); fuera(); })));
  dialogo("Miembro",...nodos);
}
async function fijados(){
  const id=app.canal(); if(!id) return;
  const m=ok(await db.from("messages").select().eq("channel_id",id).eq("pinned",true).order("id"));
  await cargarPerfiles(m.map(x=>x.user_id));
  dialogo("Mensajes fijados",...(m.length?m.map(app.resumirMensaje):[el("p",{textContent:"Todavía no hay ninguno."})]));
}

/* ---------- ajustes ---------- */
async function ajustes(id,pestana="General"){
  const d=await cargar(id), ir=p=>ajustes(id,p||pestana), listo=()=>{ app.refrescar(); ir(); };
  const nodos=[];

  if(pestana==="General"){
    if(d.puede("server")){
      const n=entrada(d.s.name,40), desc=entrada(d.s.description,200), aTodos=el("input",{type:"checkbox",checked:d.s.everyone_open!==false}), cara=el("span",{className:"ava cambiable",title:"Cambiar icono",textContent:d.s.name.slice(0,2).toUpperCase()}); let foto=null;
      if(d.s.icon_path){ cara.style.backgroundImage=`url("${publica(d.s.icon_path)}")`; cara.textContent=""; }
      const cambiar=async()=>{ const f=await app.elegirFoto("servidor"); if(f){ foto=f; cara.textContent=""; cara.style.backgroundImage=`url("${URL.createObjectURL(f)}")`; } }; cara.onclick=cambiar;
      nodos.push(el("div",{className:"fila icono-servidor"},cara,boton("Cambiar icono",cambiar)),campo("Nombre",n),campo("Descripción",desc),
        subtitulo("Permisos de todos"),el("label",{className:"linea"},aTodos,el("span",{},"Cualquier miembro puede mencionar a @todos",el("small",{textContent:"Avisa a todo el canal a la vez."}))),
        boton("Guardar cambios",async()=>{
          try{
            const c={name:n.value.trim()||d.s.name,description:desc.value,everyone_open:aTodos.checked};
            const ruta=await app.subirImagen(foto,"servidor"); if(ruta) c.icon_path=ruta;
            ok(await db.from("servers").update(c).eq("id",id)); if(ruta&&d.s.icon_path) await db.storage.from("perfiles").remove([d.s.icon_path]); listo();
          }catch(x){ avisar(x.message); }
        },""));
    } else nodos.push(el("p",{textContent:d.s.description}));
    const dueno=d.s.owner===d.yo;
    nodos.push(subtitulo("Invitaciones"),renglon(icono("invitar"),"Invitar con un enlace","Crea uno y pásaselo a quien quieras",()=>app.invitar(d.s)));
    if(d.puede("server")) nodos.push(renglon(icono("candado"),"Anular el enlace permanente","El que ya hayas compartido dejará de valer",async()=>{ ok(await db.rpc("new_invite",{s:id})); avisar("El enlace permanente anterior ya no sirve"); listo(); }));
    nodos.push(subtitulo("Zona peligrosa"),boton(dueno?"Borrar servidor":"Salir del servidor",()=>confirmar(dueno?"Se borrarán todos sus canales y mensajes.":"Saldrás de este servidor.",async()=>{
      ok(dueno ? await db.from("servers").delete().eq("id",id) : await db.from("members").delete().eq("server_id",id).eq("user_id",d.yo));
      $("#dlg").close(); app.irAAmigos();
    })));
  }
  if(pestana==="Canales"){
    nodos.push(el("div",{className:"fila"},boton("+ Canal",async()=>{ await nuevoCanal(d); ir(); },""),boton("+ Categoría",async()=>{ await nuevaCategoria(d); ir(); })));
    const suyos=k=>d.canales.filter(c=>(d.cats.some(x=>x.id===c.category_id)?c.category_id:null)===k).map(c=>renglon(icono(esVoz(c)?"altavoz":"almohadilla"),sinVoz(c.name),[c.private&&"Privado",c.readonly&&"Solo lectura"].filter(Boolean).join(" · "),()=>editarCanal(d,c)));
    nodos.push(...suyos(null));
    for(const [i,k] of d.cats.entries()){
      const subir=botonIcono("arriba","Subir la categoría",async()=>{
        const orden=[...d.cats]; [orden[i-1],orden[i]]=[orden[i],orden[i-1]];
        for(const [n,x] of orden.entries()) ok(await db.from("categories").update({position:n}).eq("id",x.id));
        listo();
      });
      const f=renglon(icono("plegar"),k.name,"",()=>editarCategoria(d,k),...(i?[subir]:[])); f.classList.add("grupo"); nodos.push(f,...suyos(k.id));
    }
  }
  if(pestana==="Roles"){
    nodos.push(boton("+ Rol",async()=>{
      const n=await pedir("Nombre del rol","",30); if(!n) return ir();
      ok(await db.from("roles").insert({server_id:id,name:n})); listo();
    },""));
    nodos.push(el("small",{textContent:"El de arriba manda más. Solo puedes tocar los que están por debajo del tuyo."}));
    for(const r of d.roles){ const p=el("i",{className:"punto"}), n=d.mr.filter(x=>x.role_id===r.id).length; p.style.background=r.color; nodos.push(renglon(p,r.name,`${n===1?"1 persona":n+" personas"} · posición ${r.position}`,r.position<d.rango(d.yo)&&(()=>editarRol(d,r)))); }
  }
  if(pestana==="Miembros") nodos.push(el("small",{textContent:`${d.miembros.length} personas. Pulsa en una para ver su ficha, darle roles o moderarla.`}),...d.miembros.map(m=>renglon(avatar(perfiles.get(m.user_id),true),nombre(perfiles.get(m.user_id))+(d.s.owner===m.user_id?" 👑":""),d.rolesDe(m.user_id).map(x=>x.name).join(", "),()=>miembro(id,m.user_id))));
  if(pestana==="Bots"){
    const r=await db.from("bots").select("id").eq("server_id",id).order("created_at");
    if(r.error) nodos.push(el("p",{textContent:"Los bots aún no están activados en esta Respawn."}));
    else {
      await cargarPerfiles(r.data.map(b=>b.id),true);
      nodos.push(el("p",{textContent:"Crea tus propios bots: con órdenes, con IA y con la personalidad que quieras, o prográmalos tú con su token."}),
        boton("+ Bot",async()=>{ const n=await pedir("Nombre de usuario del bot","",20); if(!n) return ir(); try{ const b=ok(await db.rpc("create_bot",{s:id,username:n})); recientes.delete(id); app.refrescar(); editarBot(d,b); }catch(x){ avisar(x.message); ir(); } },""),
        ...r.data.map(b=>renglon(avatar(perfiles.get(b.id)),nombre(perfiles.get(b.id)),"Bot",()=>editarBot(d,b.id))));
    }
  }
  if(pestana==="Baneados"){
    const b=ok(await db.from("bans").select().eq("server_id",id));
    await cargarPerfiles(b.map(x=>x.user_id));
    nodos.push(...(b.length?b.map(x=>renglon(avatar(perfiles.get(x.user_id)),nombre(perfiles.get(x.user_id)),"Pulsa para quitarle el ban",async()=>{
      ok(await db.from("bans").delete().eq("server_id",id).eq("user_id",x.user_id)); ir(); })):[el("p",{textContent:"Nadie está baneado."})]));
  }
  ventana(d.s.name,secciones(d),pestana,nodos);
}
async function editarBot(d,id){
  const b=ok(await db.from("bots").select("ai,persona,commands").eq("id",id).single()); await cargarPerfiles([id],true); const p=perfiles.get(id), volver=()=>ajustes(d.s.id,"Bots");
  const n=entrada(nombre(p),32), area=(value,max,placeholder)=>el("textarea",{value,maxLength:max,placeholder,rows:4});
  const ord=area(b.commands,6000,"!hola = ¡Hola, {usuario}!"), per=area(b.persona,1500,"Eres simpático y sabes de música…"), ia=el("input",{type:"checkbox",checked:b.ai});
  dentro(d,"Bots","Bot @"+p.username,campo("Nombre visible",n),campo("Órdenes, una por línea",ord),el("label",{className:"linea"},ia,el("span",{},"Contestar con IA",el("small",{textContent:"Cuando mencionen a @"+p.username}))),campo("Personalidad",per),
    boton("Guardar",async()=>{ try{ ok(await db.rpc("edit_bot",{b:id,name:n.value,ai:ia.checked,persona:per.value,commands:ord.value})); await cargarPerfiles([id],true); app.refrescar(); volver(); }catch(x){ avisar(x.message); } },""),
    boton("Crear un token nuevo para programarlo",()=>preguntar("Token nuevo","El anterior dejará de valer.","Crear",async()=>{ const t=ok(await db.rpc("bot_token",{b:id})), i=el("input",{value:t,readOnly:true}); dialogo("Token de @"+p.username,i,el("small",{textContent:"Guárdalo ahora: no se vuelve a mostrar. Quien lo tenga puede escribir como tu bot."}),boton("Copiar",async()=>{ try{ await navigator.clipboard.writeText(t); avisar("Token copiado"); }catch{ i.select(); } },"")); })),
    boton("Borrar bot",()=>confirmar("Se borrará el bot y sus mensajes.",async()=>{ ok(await db.rpc("delete_bot",{b:id})); recientes.delete(d.s.id); app.refrescar(); volver(); })));
}
function editarCategoria(d,k){
  const n=entrada(k.name,30), volver=()=>{ app.refrescar(); ajustes(d.s.id,"Canales"); };
  dentro(d,"Canales","Categoría",campo("Nombre",n),
    boton("Guardar",async()=>{ ok(await db.from("categories").update({name:n.value.trim()||k.name}).eq("id",k.id)); volver(); },""),
    boton("Borrar categoría",()=>confirmar("Sus canales no se borran.",async()=>{ ok(await db.from("categories").delete().eq("id",k.id)); volver(); })));
}
function editarCanal(d,c){
  const n=entrada(c.name,30), t=entrada(c.topic,200), pos=el("input",{type:"number",value:c.position,min:0,max:999});
  const cat=el("select",{},el("option",{value:"",textContent:"Sin categoría"}),...d.cats.map(k=>el("option",{value:k.id,textContent:k.name,selected:k.id===c.category_id})));
  let privado=c.private, lectura=c.readonly;
  const elegidos=new Set(d.cr.filter(x=>x.channel_id===c.id).map(x=>x.role_id));
  const volver=()=>{ app.refrescar(); ajustes(d.s.id,"Canales"); };
  dentro(d,"Canales","Canal",campo("Nombre",n),campo("Tema del canal",t),campo("Categoría",cat),campo("Orden (menor va antes)",pos),
    subtitulo("Quién puede entrar y escribir"),casilla("Solo lectura",lectura,v=>lectura=v,"Solo escriben los moderadores."),
    casilla("Canal privado",privado,v=>privado=v,"Solo lo ven los roles que marques aquí debajo."),
    ...d.roles.map(r=>casilla(r.name,elegidos.has(r.id),v=>v?elegidos.add(r.id):elegidos.delete(r.id))),
    boton("Guardar",async()=>{
      ok(await db.from("channels").update({name:n.value.trim()||c.name,topic:t.value,category_id:cat.value||null,position:Math.min(999,Math.max(0,+pos.value||0)),private:privado,readonly:lectura}).eq("id",c.id));
      ok(await db.from("channel_roles").delete().eq("channel_id",c.id));
      if(elegidos.size) ok(await db.from("channel_roles").insert([...elegidos].map(role_id=>({channel_id:c.id,role_id}))));
      volver();
    },""),
    boton("Borrar canal",()=>confirmar("Se borrarán sus mensajes.",async()=>{
      ok(await db.from("channels").delete().eq("id",c.id)); if(app.canal()===c.id) app.cerrarChat(); volver(); })));
}
function editarRol(d,r){
  const n=entrada(r.name,30), color=el("input",{type:"color",value:r.color});
  const rango=el("input",{type:"number",value:r.position,min:1,max:999});
  const c={}, volver=()=>{ app.refrescar(); ajustes(d.s.id,"Roles"); };
  dentro(d,"Roles","Rol",campo("Nombre",n),campo("Color",color),campo("Rango (mayor manda más)",rango),subtitulo("Permisos"),
    ...Object.entries(PERMISOS).map(([k,t])=>{ c[k]=r[k]; const x=casilla(t,r[k],v=>c[k]=v); x.querySelector("input").disabled=!d.puede(k.slice(2)); return x; }),
    boton("Guardar",async()=>{
      ok(await db.from("roles").update({...c,name:n.value.trim()||r.name,color:color.value,position:Math.min(999,Math.max(1,Math.round(+rango.value)||1))}).eq("id",r.id));
      volver();
    },""),
    boton("Borrar rol",()=>confirmar("Se quitará a todos los que lo tengan.",async()=>{ ok(await db.from("roles").delete().eq("id",r.id)); volver(); })));
}

$("#ver-miembros").onclick=()=>{
  const c=$("#miembros"); c.hidden=!c.hidden;
  if(matchMedia("(min-width:1000px)").matches) guardado.poner("miembros",!c.hidden);
};
$("#ver-fijados").onclick=fijados;
return {
  lista, alAbrir, cerrar, pintarMiembros, olvidar:()=>recientes.clear(),
  miembros:()=>abierto?.miembros.map(m=>m.user_id),
  color:u=>abierto?.rolesDe(u)[0]?.color,
  modera:()=>!!abierto?.puede("messages"),
  todos:()=>!!abierto && (abierto.s.everyone_open!==false || abierto.puede("messages")),
  icono:s=>s.icon_path?publica(s.icon_path):null
};
}
