// Llamadas de voz, cámara y pantalla. El sonido y el vídeo van directos entre los participantes (WebRTC);
// Supabase solo sirve para que se encuentren. Cada persona se conecta con todas las demás.
const LLAMANDO="📞 Llamando…", EN_CURSO="📞 Llamada en curso", PERDIDA="📞 Llamada perdida", RECHAZADA="📞 Llamada rechazada";
const VOZ="🔊"; // un canal cuyo nombre empieza así es un canal de voz
const esVoz = c => !!c?.name?.startsWith(VOZ);
const sinVoz = n => n.startsWith(VOZ) ? n.slice(VOZ.length).trim() : n;
// Supabase cierra la sala a quien se anuncia más de 5 veces en 30 s: se envía menos y siempre lo último
function anunciador(ch){
  let fichas=4, cuando=Date.now(), ultimo, dicho, reloj=0;
  const mandar=()=>{
    reloj=0; const t=JSON.stringify(ultimo); if(t===dicho) return;
    const ya=Date.now(); fichas=Math.min(4,fichas+(ya-cuando)/6500); cuando=ya;
    if(fichas<1){ reloj=setTimeout(mandar,(1-fichas)*6500+20); return; }
    fichas--; dicho=t; ultimo?ch.track(ultimo):ch.untrack();
  };
  return {decir:x=>{ ultimo=x; if(!reloj) mandar(); }, otra:()=>{ clearTimeout(reloj); dicho=undefined; fichas=4; cuando=Date.now(); mandar(); }, parar:()=>clearTimeout(reloj)};
}
const espera = n => Math.min(15000,300*2**Math.min(6,n)); // entre un intento y otro

function Llamadas(app){
const {db,ok,avisar,dialogo,nombre,perfiles,avatar,portada}=app;
const ICE=window.CONFIG.ice||[{urls:["stun:stun.l.google.com:19302","stun:stun.cloudflare.com:3478"]}];
let L=null, entrante=null;
const vigente = l => l===L && l!==null;
const caja=$("#llamada"), escena=el("div",{className:"escena"}), rejilla=el("div",{className:"rejilla"}), cinta=el("div",{className:"cinta"}), mandos=el("div",{className:"mandos"}), barra=el("div",{id:"barra-voz",hidden:true});
caja.append(cinta,escena,rejilla,mandos);
let marcaMandos="";
const contexto=()=>Sonidos.ctx();

/* ---------- entrar y salir ---------- */
async function unirse(canal,contestando=false){
  if(L?.canal===canal) return;
  if(!window.RTCPeerConnection) return avisar("Este navegador no permite llamadas");
  pararTono(); if(L) await colgar();
  const l=L={canal,ses:crypto.randomUUID(),pares:new Map(),ausentes:new Map(),gente:new Map(),nodos:new Map(),permitidos:new Set(),
    voz:null,cam:null,pan:null,mudo:false,sordo:false,inicio:null,mensaje:null,ch:null,estado:"Conectando…",timbre:0,reloj:0,n:0,vuelta:0};
  pintar();
  try{
    try{ l.voz=await pedirMicro(); }
    catch{ l.mudo=true; if(vigente(l)) avisar("Sin micrófono: entras solo para escuchar"); }
    if(!vigente(l)) return soltar(l);
    await cargarPermitidos(l);
    await conectar(l);
    if(!vigente(l)) return soltar(l);
  }catch(x){ if(vigente(l)){ avisar("No se pudo entrar en la llamada: "+x.message); await colgar(); } else soltar(l); return; }
  l.estado=""; if(l.voz) medir(l,l.ses,l.voz); l.reloj=setInterval(()=>latido(l),150);
  app.anunciar(); pintar();
  const c=app.indice().get(canal);
  if(c && !c.server_id && !contestando) setTimeout(()=>llamarAmigo(l),900); // da tiempo a ver si ya está dentro
}
async function llamarAmigo(l){
  if(!vigente(l) || l.gente.size) return;
  const r=await db.from("messages").insert({channel_id:l.canal,content:LLAMANDO}).select().single();
  if(r.error){ if(vigente(l)){ avisar(r.error.message); colgar(); } return; }
  l.mensaje=r.data; app.mostrar(r.data);
  if(!vigente(l)) return cerrarMensaje(l);
  if(l.gente.size) return contestada(l);
  sonar(false); l.estado="Llamando…"; pintar();
  l.timbre=setTimeout(()=>{ if(vigente(l) && !l.inicio){ avisar("No contesta"); colgar(); } },40000);
}
async function anotar(l,content){
  const r=await db.from("messages").update({content}).eq("id",l.mensaje.id).select().single(); if(!r.error) app.mostrar(r.data);
}
function contestada(l){
  if(l.inicio) return; l.inicio=Date.now(); l.estado=""; clearTimeout(l.timbre); pararTono(); if(l.mensaje) anotar(l,EN_CURSO);
}
async function cerrarMensaje(l){
  if(!l.mensaje) return; const s=l.inicio?Math.round((Date.now()-l.inicio)/1000):0;
  await anotar(l,l.inicio?`📞 Llamada de ${s<60?s+" s":Math.round(s/60)+" min"}`:PERDIDA);
}
function soltar(l){
  clearInterval(l.reloj); clearTimeout(l.timbre); l.ausentes.forEach(clearTimeout);
  for(const s of [l.voz,l.cam,l.pan]) s?.getTracks().forEach(t=>t.stop());
  for(const p of [...l.pares.values()]) cerrarPar(l,p);
  l.medidores?.forEach(m=>m.f.disconnect()); l.an?.parar(); const ch=l.ch; l.ch=null; if(ch) db.removeChannel(ch);
}
async function colgar(){
  const l=L; if(!l) return; L=null; pararTono(); Sonidos.tocar("colgar"); rejilla.replaceChildren(); escena.replaceChildren(); $("main").classList.remove("teatro"); pintar(); app.anunciar();
  try{ await l.ch?.send({type:"broadcast",event:"adios",payload:{de:l.ses}}); }catch{}
  soltar(l); try{ await cerrarMensaje(l); }catch{}
}
addEventListener("pagehide",()=>{ if(L){ L.ch?.send({type:"broadcast",event:"adios",payload:{de:L.ses}}); soltar(L); } });

// Solo se conecta con quien pertenece a ese chat
async function cargarPermitidos(l){
  const c=app.indice().get(l.canal); if(!c) throw new Error("ese chat ya no está disponible");
  const ids=c.server_id ? ok(await db.from("members").select("user_id").eq("server_id",c.server_id)).map(x=>x.user_id) : [c.dm_a,c.dm_b];
  l.permitidos=new Set(ids); await app.cargarPerfiles(ids);
}
async function revisar(){ // cambios de miembros o canales
  const l=L; if(!l) return;
  if(!app.indice().has(l.canal)){ avisar("Has salido de la llamada: ya no tienes acceso a ese canal"); return colgar(); }
  try{ await cargarPermitidos(l); }catch{ return; }
  if(!vigente(l)) return;
  for(const p of [...l.pares.values()]) if(!l.permitidos.has(p.uid)){ l.gente.delete(p.ses); cerrarPar(l,p); }
  sincronizar(l); pintar();
}

/* ---------- encuentro ---------- */
// Con llamadas.sql instalado, el canal es privado y la base de datos decide quién entra. Sin él, se usa uno abierto con nombre secreto (el UUID).
async function conectar(l){
  await db.realtime.setAuth?.();
  let r=await intentar(l,true);
  if(r==="permiso") r=await intentar(l,false);
  if(r!=="ok") throw new Error("no hay conexión con el servidor");
}
function intentar(l,privado){
  return new Promise(res=>{
    const ch=db.channel((privado?"llamada:":"llamada-abierta:")+l.canal,{config:{private:privado,presence:{key:l.ses},broadcast:{self:false}}});
    const an=anunciador(ch); let resuelto=false; const fin=r=>{ if(resuelto) return; resuelto=true; if(r!=="ok"){ if(l.ch===ch) l.ch=null; db.removeChannel(ch); } res(r); };
    ch.on("presence",{event:"sync"},()=>{ if(l.ch===ch) sincronizar(l); })
      .on("broadcast",{event:"adios"},({payload})=>fuera(l,payload?.de))
      .on("broadcast",{event:"senal"},({payload})=>recibir(l,payload))
      .on("broadcast",{event:"estado"},({payload:x})=>{ const a=l.gente.get(x?.de); if(l.ch===ch && a && a.u===x.u && (a.n||0)<x.n){ l.gente.set(x.de,x); pintar(); } });
    l.ch=ch; l.an=an;
    ch.subscribe((s,err)=>{
      if(l.ch!==ch) return fin("red");
      if(s==="SUBSCRIBED"){ l.vuelta=0; fin("ok"); an.otra(); contarme(l); return; }
      if(!resuelto) return fin(privado&&/unauthori|permission|polic|private/i.test(err?.message||"")?"permiso":"red");
      l.ch=null; an.parar(); db.removeChannel(ch); volver(l,privado); // la sala se ha cerrado en plena llamada
    });
  });
}
function volver(l,privado){
  setTimeout(async()=>{
    if(!vigente(l)) return; await db.realtime.setAuth?.(); const r=await intentar(l,privado); if(!vigente(l) || r==="ok") return;
    if(r==="permiso"){ avisar("Has salido de la llamada: ya no tienes acceso a ese canal"); colgar(); } else volver(l,privado);
  },espera(l.vuelta++));
}
const estado = (l,x) => ({u:app.yo().id,mudo:l.mudo,sordo:l.sordo,cam:l.cam?.id||null,pan:l.pan?.id||null,n:l.n,...x});
const repetirme = l => l.ch?.send({type:"broadcast",event:"estado",payload:estado(l,{de:l.ses})});
// La presencia va con cupo; el aviso directo llega al momento
function contarme(l){ l.n++; l.an?.decir(estado(l)); return repetirme(l); }
function sincronizar(l){
  if(!vigente(l) || !l.ch) return;
  const ahora=l.ch.presenceState();
  for(const [ses,metas] of Object.entries(ahora)){
    const m=metas.at(-1); if(ses===l.ses || m.u===app.yo().id || !l.permitidos.has(m.u)) continue;
    clearTimeout(l.ausentes.get(ses)); l.ausentes.delete(ses);
    const v=l.gente.get(ses), nuevo=!v; if(nuevo || !m.n || m.n>=(v.n||0)) l.gente.set(ses,m);
    if(!l.pares.has(ses)) crearPar(l,ses,m.u);
    if(nuevo){ aviso(true); contestada(l); repetirme(l); }
  }
  // Un corte breve de la conexión con Supabase no tira la llamada
  for(const ses of l.gente.keys()) if(!ahora[ses] && !l.ausentes.has(ses)) l.ausentes.set(ses,setTimeout(()=>irse(l,ses),8000));
  pintar();
}
function irse(l,ses){ // mientras siga la conexión directa, no se echa a nadie
  if(l.pares.get(ses)?.pc.connectionState==="connected") l.ausentes.set(ses,setTimeout(()=>irse(l,ses),2000)); else fuera(l,ses);
}
function fuera(l,ses){
  if(!vigente(l) || !l.gente.has(ses)) return;
  clearTimeout(l.ausentes.get(ses)); l.ausentes.delete(ses); l.gente.delete(ses); const p=l.pares.get(ses); if(p) cerrarPar(l,p);
  aviso(false); pintar();
  if(!l.gente.size && l.mensaje) colgar(); // en un chat privado, si el otro cuelga se acaba
  else if(!l.gente.size && !app.indice().get(l.canal)?.server_id) colgar();
}

/* ---------- conexión con cada persona ---------- */
function crearPar(l,ses,uid){
  const pc=new RTCPeerConnection({iceServers:ICE});
  const p={ses,uid,pc,educado:l.ses<ses,ofreciendo:false,ignora:false,listo:false,intento:Date.now(),veces:0,espera:[],flujos:new Map(),audios:new Map(),cand:[],cola:Promise.resolve()};
  l.pares.set(ses,p);
  // Solo uno de los dos empieza. Si ambos ofrecen a la vez, Chrome anula una oferta y a veces deja de buscar conexión
  if(!p.educado){ if(!l.voz) pc.addTransceiver("audio",{direction:"recvonly"}); ponerPistas(l,p); }
  pc.onnegotiationneeded=async()=>{
    try{ p.ofreciendo=true; await pc.setLocalDescription(); enviar(l,p,{desc:{type:pc.localDescription.type,sdp:pc.localDescription.sdp}}); }
    catch(x){ console.warn("negociación",x); } finally{ p.ofreciendo=false; }
  };
  pc.onicecandidate=({candidate})=>{
    if(!candidate) return; p.cand.push(candidate.toJSON());
    p.envio??=setTimeout(()=>{ p.envio=null; enviar(l,p,{cand:p.cand.splice(0)}); },120); // en grupo, para no saturar
  };
  pc.ontrack=({track,streams:[s]})=>{
    if(!s) return; p.flujos.set(s.id,s);
    s.onremovetrack=()=>{ if(!s.getTracks().length){ p.flujos.delete(s.id); const a=p.audios.get(s.id); if(a) callar(a); p.audios.delete(s.id); } pintar(); };
    if(track.kind==="audio" && !p.audios.has(s.id)){
      const a=el("audio",{autoplay:true,srcObject:s,hidden:true}); p.audios.set(s.id,a); document.body.append(a);
      const sal=guardado.leer("altavoz",""); if(sal) a.setSinkId?.(sal).catch(()=>{});
      a.play().catch(()=>{}); volumen(l,p); medir(l,ses,s);
    }
    pintar();
  };
  pc.onsignalingstatechange=()=>{ if(pc.signalingState==="stable" && l.pan) l.pares.forEach(x=>ajustarPantalla(l,x)); };
  pc.onconnectionstatechange=()=>{
    if(pc.connectionState==="connected") p.fallo=false;
    if(pc.connectionState==="failed"){ p.fallo=true; if(!p.educado) pc.restartIce(); }
    pintar();
  };
  return p;
}
function ponerPistas(l,p){ if(p.listo) return; p.listo=true; for(const s of [l.voz,l.cam,l.pan]) s?.getTracks().forEach(t=>p.pc.addTrack(t,s)); prepararPantalla(l,p); }
// Las señales pueden perderse: si en unos segundos no hay conexión, se vuelve a intentar
function vigilar(l){
  for(const p of [...l.pares.values()]){
    if(p.pc.connectionState==="connected"){ p.intento=Date.now(); p.veces=0; continue; }
    if(p.educado || Date.now()-p.intento<6000) continue;
    p.intento=Date.now(); const d=p.pc.localDescription, sinRespuesta=p.pc.signalingState==="have-local-offer";
    if(!sinRespuesta && ++p.veces>3){ cerrarPar(l,p); crearPar(l,p.ses,p.uid); continue; }
    if(sinRespuesta) enviar(l,p,{desc:{type:d.type,sdp:d.sdp}}); else p.pc.restartIce();
  }
}
function cerrarPar(l,p){ l.pares.delete(p.ses); clearTimeout(p.envio); p.pc.onconnectionstatechange=null; p.pc.close(); p.audios.forEach(callar); l.medidores?.get(p.ses)?.f.disconnect(); l.medidores?.delete(p.ses); }
const sesion = d => /^o=\S+ (\S+)/m.exec(d?.sdp||"")?.[1];
const enviar = (l,p,x) => l.ch?.send({type:"broadcast",event:"senal",payload:{de:l.ses,u:app.yo().id,para:p.ses,...x}});
function recibir(l,x){
  if(!vigente(l) || x?.para!==l.ses || !l.permitidos.has(x.u) || x.u===app.yo().id) return;
  let p=l.pares.get(x.de); const s=sesion(x.desc); if(p && p.uid!==x.u) return;
  if(p?.sesion && s && p.sesion!==s){ cerrarPar(l,p); p=null; if(!(l.ses<x.de)) return void crearPar(l,x.de,x.u); } // la otra parte ha empezado de cero
  p??=crearPar(l,x.de,x.u); if(s) p.sesion=s;
  p.cola=p.cola.then(async()=>{
    const pc=p.pc;
    if(x.desc){
      const choque=x.desc.type==="offer" && (p.ofreciendo||pc.signalingState!=="stable");
      p.ignora=!p.educado && choque; if(p.ignora) return;
      await pc.setRemoteDescription(x.desc);
      if(x.desc.type==="offer"){ ponerPistas(l,p); await pc.setLocalDescription(); enviar(l,p,{desc:{type:pc.localDescription.type,sdp:pc.localDescription.sdp}}); }
    }
    p.espera.push(...(x.cand||[])); if(!pc.remoteDescription) return; // si llegan antes que la oferta, se guardan
    for(const c of p.espera.splice(0)) try{ await pc.addIceCandidate(c); }catch(e){ if(!p.ignora) console.warn("candidato",e); }
  }).catch(e=>console.warn("señal",e));
}

/* ---------- calidad de la pantalla compartida ---------- */
const CALIDADES={"2k60":{t:"2K · 60 fps",w:2560,h:1440,f:60,b:18e6},"1080p60":{t:"1080p · 60 fps",w:1920,h:1080,f:60,b:10e6},"1080p30":{t:"1080p · 30 fps",w:1920,h:1080,f:30,b:5e6},"720p30":{t:"720p · 30 fps (poca conexión)",w:1280,h:720,f:30,b:2.5e6}};
const calidad=()=>CALIDADES[guardado.leer("calidad","2k60")]||CALIDADES["2k60"], juego=()=>guardado.leer("modoPantalla","juego")==="juego";
// H.264 High es el que mantiene 2K a 60 usando la tarjeta gráfica; el resto queda como alternativa
const puesto=c=>/H264/i.test(c.mimeType)?(/profile-level-id=64/i.test(c.sdpFmtpLine)?0:2):/VP9/i.test(c.mimeType)&&/profile-id=0/.test(c.sdpFmtpLine)?1:3;
function prepararPantalla(l,p){
  const pista=l.pan?.getVideoTracks()[0], tr=pista&&p.pc.getTransceivers().find(t=>t.sender.track===pista); if(!tr) return;
  try{ const c=RTCRtpSender.getCapabilities("video").codecs; tr.setCodecPreferences?.(c.map((x,i)=>[puesto(x),i,x]).sort((a,b)=>a[0]-b[0]||a[1]-b[1]).map(x=>x[2])); }catch(x){ console.info("códec",x.message); }
}
async function ajustarPantalla(l,p){
  const pista=l.pan?.getVideoTracks()[0], s=pista&&p.pc.getSenders().find(x=>x.track===pista); if(!s) return;
  const q=l.calidad, d=s.getParameters(); if(!d.encodings?.length) return;
  // Con mucha gente se reparte la subida: cada persona recibe su propia copia
  Object.assign(d.encodings[0],{maxBitrate:Math.round(q.b*Math.min(1,3/l.pares.size)),maxFramerate:q.f,scaleResolutionDownBy:Math.max(1,(pista.getSettings().height||q.h)/q.h),priority:"high"});
  d.degradationPreference=juego()?"maintain-framerate":"maintain-resolution";
  try{ await s.setParameters(d); }catch(x){ console.info("calidad",x.message); }
}
function compartir(){
  if(!L) return; if(L.pan) return apagar(L,"pan");
  const lista=(obj,clave,def)=>el("select",{onchange:e=>guardado.poner(clave,e.target.value)},...Object.entries(obj).map(([v,t])=>el("option",{value:v,textContent:t.t||t,selected:v===guardado.leer(clave,def)})));
  dialogo("Compartir pantalla",el("label",{},"Calidad",lista(CALIDADES,"calidad","2k60")),
    el("label",{},"Dar prioridad a",lista({juego:"Fluidez (juegos y vídeos)",texto:"Nitidez (texto y programas)"},"modoPantalla","juego")),
    el("small",{textContent:"La imagen nunca supera la resolución de tu monitor. 2K a 60 necesita unos 18 Mbps de subida por cada persona que te vea; si no llega, baja sola la calidad para no cortarse."}),
    boton("Elegir pantalla",()=>{ $("#dlg").close(); alternar("pan"); },""));
}

/* ---------- micrófono, cámara y pantalla ---------- */
const limpieza=()=>guardado.leer("limpieza","ruido");
function opcionesMicro(){ const id=guardado.leer("micro",""), m=limpieza(); return {echoCancellation:true,noiseSuppression:m==="ruido",autoGainControl:m!=="voz",...(id?{deviceId:{ideal:id}}:{})}; }
let modulo=null;
async function pedirMicro(){
  const s=await navigator.mediaDevices.getUserMedia({audio:opcionesMicro()}); if(limpieza()!=="voz") return s;
  let c;
  try{
    modulo??=await WebAssembly.compile(await (await fetch("limpia.wasm")).arrayBuffer());
    c=new AudioContext({sampleRate:48000,latencyHint:"interactive"}); await c.audioWorklet.addModule("aislar.js"); c.resume();
    const sale=c.createMediaStreamDestination(); sale.channelCount=1;
    c.createMediaStreamSource(s).connect(new AudioWorkletNode(c,"aislar",{numberOfInputs:1,numberOfOutputs:1,outputChannelCount:[1],channelCount:1,channelCountMode:"explicit",processorOptions:{modulo}})).connect(sale);
    const t=sale.stream.getAudioTracks()[0], parar=t.stop.bind(t); t.stop=()=>{ parar(); s.getTracks().forEach(x=>x.stop()); if(c.state!=="closed") c.close(); };
    return sale.stream;
  }catch{ c?.close(); s.getAudioTracks()[0].applyConstraints({...opcionesMicro(),noiseSuppression:true}).catch(()=>{}); avisar("Este navegador no permite el aislamiento de voz"); return s; }
}
function silencio(l,mudo,sordo){
  l.mudo=mudo||!l.voz; l.sordo=sordo; l.voz?.getAudioTracks().forEach(t=>t.enabled=!l.mudo); Sonidos.tocar(l.mudo?"silenciar":"activar");
  l.pares.forEach(p=>volumen(l,p)); contarme(l); pintar();
}
async function mudo(){
  const l=L; if(!l) return;
  if(!l.voz){ await cambiarMicro(); if(!vigente(l) || !l.voz) return; l.mudo=true; }
  silencio(l,!l.sordo&&!l.mudo,false);
}
function ensordecer(){ const l=L; if(!l) return; if(!l.sordo) l.antes=l.mudo; silencio(l,l.sordo?!!l.antes:true,!l.sordo); } // al volver a oír, el micro queda como estaba
function volumen(l,p){
  const v=Math.min(4,Math.max(0,guardado.leer("volumen:"+p.uid,100)/100));
  p.audios.forEach(a=>{ if(v>1) amplificar(a); if(a.ganancia) a.ganancia.gain.value=v; a.volume=a.ganancia?1:v; a.muted=l.sordo; });
}
// El navegador no pasa del 100 %: por encima se amplifica, con un limitador para que no chirríe
function amplificar(a){
  if(a.ganancia) return;
  try{
    const c=contexto(), s=a.srcObject, g=c.createGain(), k=c.createDynamicsCompressor(), d=c.createMediaStreamDestination();
    k.threshold.value=-3; k.knee.value=3; k.ratio.value=20; k.attack.value=.002; k.release.value=.1;
    a.fuente=c.createMediaStreamSource(s); a.fuente.connect(g).connect(k).connect(d);
    a.crudo=el("audio",{muted:true,srcObject:s}); a.crudo.play().catch(()=>{});
    a.srcObject=d.stream; a.ganancia=g; a.play().catch(()=>{});
  }catch{}
}
function callar(a){ a.fuente?.disconnect(); if(a.crudo) a.crudo.srcObject=null; a.srcObject=null; a.remove(); }
async function alternar(que){
  const l=L; if(!l) return;
  if(l[que]) return apagar(l,que);
  let s;
  try{
    s=que==="cam" ? await navigator.mediaDevices.getUserMedia({video:{width:{ideal:1280},height:{ideal:720},frameRate:{ideal:30}}})
      : await navigator.mediaDevices.getDisplayMedia({video:{width:{ideal:calidad().w},height:{ideal:calidad().h},frameRate:{ideal:calidad().f}},audio:true});
  }catch(x){ if(x.name!=="NotAllowedError"||que==="cam") avisar(que==="cam"?"No se pudo usar la cámara":"Tu dispositivo no permite compartir la pantalla"); return; }
  if(!vigente(l) || l[que]) return s.getTracks().forEach(t=>t.stop());
  l[que]=s; if(que==="pan"){ l.calidad=calidad(); s.getVideoTracks()[0].contentHint=juego()?"motion":"detail"; }
  s.getVideoTracks()[0].onended=()=>apagar(l,que);
  await contarme(l); l.pares.forEach(p=>{ if(!p.listo) return; s.getTracks().forEach(t=>p.pc.addTrack(t,s)); if(que==="pan") prepararPantalla(l,p); }); pintar();
}
function apagar(l,que){
  const s=l[que]; if(!s) return; l[que]=null; const suyas=new Set(s.getTracks()); suyas.forEach(t=>t.stop());
  l.pares.forEach(p=>p.pc.getSenders().forEach(x=>{ if(suyas.has(x.track)) p.pc.removeTrack(x); })); if(vigente(l)){ contarme(l); pintar(); }
}
async function dispositivos(){
  const d=await navigator.mediaDevices.enumerateDevices();
  const lista=(tipo,clave,fn)=>el("select",{onchange:e=>{ guardado.poner(clave,e.target.value); fn(e.target.value); }},el("option",{value:"",textContent:"El del sistema"}),
    ...d.filter(x=>x.kind===tipo&&x.deviceId&&x.deviceId!=="default").map(x=>el("option",{value:x.deviceId,textContent:x.label||"Dispositivo",selected:x.deviceId===guardado.leer(clave,"")})));
  app.mios("Voz y micrófono",subtitulo("Dispositivos"),el("label",{},"Micrófono",lista("audioinput","micro",cambiarMicro)),
    el("label",{},"Altavoz",lista("audiooutput","altavoz",id=>L?.pares.forEach(p=>p.audios.forEach(a=>a.setSinkId?.(id).catch(()=>avisar("No se pudo cambiar el altavoz")))))),
    subtitulo("Ruido de fondo"),...[["ruido","Quitar el ruido","Calla el ventilador, el teclado y los ruidos de fondo. Va bien para casi todo el mundo."],["voz","Aislamiento de voz","Deja pasar solo tu voz: calla también la tele y a la gente que hable más lejos que tú. Acerca el micrófono a la boca."],["nada","No quitar nada","Tu micrófono tal cual, para música o micros de estudio."]].map(([value,n,d])=>
      el("label",{className:"opcion"},el("input",{type:"radio",name:"limpieza",value,checked:value===limpieza(),onchange:()=>{ guardado.poner("limpieza",value); cambiarMicro(); }}),el("span",{},el("b",{textContent:n}),el("small",{textContent:d})))),
    el("small",{textContent:"El volumen de cada persona se ajusta en su recuadro. Ctrl+Mayús+M silencia el micrófono."}));
}
async function cambiarMicro(){
  const l=L; if(!l) return; let s;
  try{ s=await pedirMicro(); }catch{ return avisar("No se pudo usar ese micrófono"); }
  if(!vigente(l)) return s.getTracks().forEach(t=>t.stop());
  const nueva=s.getAudioTracks()[0]; nueva.enabled=!l.mudo;
  if(!l.voz){ l.voz=s; l.pares.forEach(p=>{ if(p.listo) p.pc.addTrack(nueva,s); }); }
  else { const vieja=l.voz.getAudioTracks()[0]; for(const p of l.pares.values()) await p.pc.getSenders().find(x=>x.track===vieja)?.replaceTrack(nueva); vieja.stop(); l.voz.removeTrack(vieja); l.voz.addTrack(nueva); }
  l.medidores?.get(l.ses)?.f.disconnect(); medir(l,l.ses,l.voz); pintar();
}

/* ---------- quién habla y sonidos ---------- */
function medir(l,ses,s){
  try{ const c=contexto(), f=c.createMediaStreamSource(s), a=c.createAnalyser(); a.fftSize=512; f.connect(a); (l.medidores??=new Map()).set(ses,{f,a,d:new Uint8Array(a.fftSize),hasta:0}); }catch{}
}
function latido(l){
  vigilar(l);
  l.medidores?.forEach((m,ses)=>{
    m.a.getByteTimeDomainData(m.d); let s=0; for(const x of m.d) s+=(x-128)**2;
    const fuerza=Math.sqrt(s/m.d.length); if(fuerza>3.5) m.hasta=Date.now()+350;
    const n=l.nodos.get(ses), habla=m.hasta>Date.now() && !(ses===l.ses?l.mudo:l.gente.get(ses)?.mudo);
    if(n){ n.classList.toggle("hablando",habla); n.style.setProperty("--nivel",habla?Math.min(1,fuerza/28).toFixed(2):0); } // el halo crece con la voz
  });
  if(l.inicio||l.gente.size){ l.desde??=Date.now(); const s=Math.floor((Date.now()-l.desde)/1000), t=`${Math.floor(s/60)}:${String(s%60).padStart(2,"0")}`; for(const x of [barra,cinta]){ const r=x.querySelector("time"); if(r) r.textContent=t; } }
}
const aviso = entra => Sonidos.tocar(entra?"entra":"sale");
const sonar = fuerte => Sonidos.repetir(fuerte?"entrante":"saliente");
const pararTono = () => Sonidos.parar();

/* ---------- llamada entrante ---------- */
function mensajeNuevo(m){
  if(m.user_id===app.yo().id) return;
  if(m.content===RECHAZADA && L?.canal===m.channel_id && !L.inicio){ avisar("Ha rechazado la llamada"); return colgar(); }
  const c=app.indice().get(m.channel_id);
  if(m.content!==LLAMANDO || !c || c.server_id || L?.canal===m.channel_id || Date.now()-new Date(m.created_at)>40000) return;
  if(app.yo().status==="ocupado" || app.silenciado(m.channel_id) || entrante) return;
  const p=perfiles.get(m.user_id), d=$("#entrante"); entrante={id:m.id,reloj:setTimeout(finEntrante,40000)};
  const rechazar=()=>{ finEntrante(); db.from("messages").insert({channel_id:m.channel_id,content:RECHAZADA}).select().single().then(r=>{ if(!r.error) app.mostrar(r.data); }); };
  const onda=el("div",{className:"ondas"},avatar(p)); d.style.setProperty("--tono",p?.color||"");
  d.replaceChildren(onda,el("h2",{textContent:nombre(p)}),el("p",{textContent:L?"Te está llamando. Si contestas, sales de la llamada actual.":"Te está llamando"}),
    el("div",{className:"fila"},botonTexto("colgar","Rechazar",rechazar,"peligro"),botonTexto("telefono","Contestar",async()=>{ finEntrante(); await app.irA(m.channel_id); unirse(m.channel_id,true); },"contestar")));
  d.oncancel=e=>{ e.preventDefault(); rechazar(); };
  d.showModal(); d.tabIndex=-1; d.focus(); sonar(true); // sin botón enfocado: un Intro al escribir no contesta ni cuelga
}
function mensajeCambiado(m){ if(entrante?.id===m.id && m.content!==LLAMANDO) finEntrante(); }
function finEntrante(){ if(!entrante) return; clearTimeout(entrante.reloj); entrante=null; pararTono(); $("#entrante").close(); }

/* ---------- pantalla ---------- */
const botonTexto=(ic,t,fn,cls)=>{ const b=boton("",fn,cls+" con-icono"); b.append(icono(ic),t); return b; };
const boton2=(ic,t,fn,cls="")=>botonIcono(ic,t,fn,"mando "+cls);
function ficha(l,ses,uid,m,p){
  let n=l.nodos.get(ses);
  if(!n){
    n=el("div",{className:"ficha"},el("video",{autoplay:true,playsInline:true,muted:true,hidden:true}),el("div",{className:"ondas"},avatar(perfiles.get(uid))),el("div",{className:"rotulo"}));
    const q=perfiles.get(uid); n.style.setProperty("--tono",q?.color||"");
    n.querySelector("video").onclick=e=>ampliar(e.target);
    if(p){
      const v=el("input",{type:"range",min:0,max:400,step:5,value:guardado.leer("volumen:"+uid,100),title:"Volumen de "+nombre(perfiles.get(uid)),oninput:e=>{ cuanto.textContent=e.target.value+" %"; guardado.poner("volumen:"+uid,+e.target.value); volumen(l,l.pares.get(ses)||p); }});
      v.setAttribute("aria-label",v.title); const cuanto=el("b",{textContent:v.value+" %"}); n.append(el("div",{className:"nivel"},icono("altavoz"),v,cuanto));
    }
    l.nodos.set(ses,n);
  }
  const s=ses===l.ses?l.cam:m.cam&&p?.flujos.get(m.cam), v=n.querySelector("video");
  if(v.srcObject!==(s||null)){ v.srcObject=s||null; if(s) v.play().catch(()=>{}); } v.hidden=!s; n.querySelector(".ondas").hidden=!!s; n.classList.toggle("con-video",!!s); v.classList.toggle("espejo",ses===l.ses);
  const e=!p?"":p.pc.connectionState==="connected"?"":p.fallo?"No conecta: una de las dos redes bloquea la conexión directa":"Conectando…";
  n.querySelector(".rotulo").replaceChildren(el("span",{className:"corto",textContent:nombre(perfiles.get(uid))+(ses===l.ses?" (tú)":"")}),...(m.mudo?[icono("micro-no")]:[]),...(m.sordo?[icono("cascos-no")]:[]),...(e?[el("small",{textContent:e})]:[]));
  return n;
}
function pantallaDe(l,ses,uid,s){
  const k=ses+":pan"; let n=l.nodos.get(k);
  if(!n){ n=el("div",{className:"ficha grande"},el("video",{autoplay:true,playsInline:true,muted:true,title:"Pulsa para ampliar"}),el("div",{className:"rotulo"},icono("pantalla"),el("span",{textContent:"Pantalla de "+nombre(perfiles.get(uid))}))); n.firstChild.onclick=e=>ampliar(e.target); n.firstChild.onresize=e=>{ let r=n.querySelector("em"); if(!r) n.querySelector(".rotulo").append(r=el("em")); r.textContent=e.target.videoHeight+"p"; }; l.nodos.set(k,n); }
  if(n.firstChild.srcObject!==s){ n.firstChild.srcObject=s; n.firstChild.play().catch(()=>{}); }
  return n;
}
const ampliar = v => document.fullscreenElement ? document.exitFullscreen() : v.requestFullscreen?.().catch(()=>{});
function pintar(){
  const l=L, aqui=!!l && app.canal()===l.canal, b=$("#llamar"), c=app.canal();
  b.hidden=!c; b.classList.toggle("activo",aqui);
  const t=aqui?"Colgar":app.indice().get(c)?.server_id?"Entrar a la voz de este canal":"Llamar"; b.title=t; b.setAttribute("aria-label",t);
  caja.hidden=!aqui; barra.hidden=!l; if(!l) return;
  const nodos=[ficha(l,l.ses,app.yo().id,{mudo:l.mudo,sordo:l.sordo},null)];
  if(l.pan) nodos.unshift(pantallaDe(l,l.ses,app.yo().id,l.pan));
  for(const [ses,m] of l.gente){
    const p=l.pares.get(ses), s=m.pan&&p?.flujos.get(m.pan); nodos.push(ficha(l,ses,m.u,m,p));
    if(s) nodos.unshift(pantallaDe(l,ses,m.u,s));
  }
  // Se tocan solo los recuadros que cambian: mover un vídeo lo detendría
  for(const x of [...rejilla.children,...escena.children]) if(!nodos.includes(x)){ x.remove(); for(const [k,v] of l.nodos) if(v===x) l.nodos.delete(k); }
  for(const n of nodos){ const sitio=n.classList.contains("grande")?escena:rejilla; if(n.parentNode!==sitio) sitio.append(n); }
  escena.hidden=!escena.children.length; rejilla.classList.toggle("tira",!escena.hidden); rejilla.dataset.n=Math.min(9,rejilla.children.length);
  const micro=()=>boton2(l.mudo?"micro-no":"micro",l.mudo?"Activar micrófono":"Silenciar micrófono",()=>mudo(),l.mudo?"apagado":"");
  const teatro=$("main").classList.contains("teatro"), marca=[l.canal,l.mudo,l.sordo,!!l.cam,!!l.pan,teatro].join();
  const estado=l.estado||(l.gente.size?"En llamada":"Esperando a alguien");
  cinta.replaceChildren(el("span",{className:"punto"+(l.gente.size?" vivo":"")}),el("b",{textContent:estado}),el("time",{}));
  if(marca!==marcaMandos || !mandos.children.length) mandos.replaceChildren(micro(),boton2(l.sordo?"cascos-no":"cascos",l.sordo?"Volver a oír":"Dejar de oír",()=>ensordecer(),l.sordo?"apagado":""),
    boton2("video",l.cam?"Apagar cámara":"Encender cámara",()=>alternar("cam"),l.cam?"encendido":""),
    ...(navigator.mediaDevices?.getDisplayMedia?[boton2("pantalla",l.pan?"Dejar de compartir":"Compartir pantalla",compartir,l.pan?"encendido":"")]:[]),
    boton2("ajustes","Micrófono y altavoz",dispositivos),boton2(teatro?"reducir":"ampliar",teatro?"Ver también el chat":"Ampliar la llamada",()=>{ $("main").classList.toggle("teatro"); pintar(); }),boton2("colgar","Colgar",colgar,"rojo"));
  marcaMandos=marca;
  barra.replaceChildren(el("button",{type:"button",className:"plano donde",title:"Ir a la llamada",onclick:()=>app.irA(l.canal)},el("b",{textContent:estado}),el("small",{},app.tituloDe(l.canal)+" ",el("time",{}))),micro(),boton2("colgar","Colgar",colgar,"rojo"));
}
document.addEventListener("keydown",e=>{ if(L && e.ctrlKey && e.shiftKey && e.key.toLowerCase()==="m"){ e.preventDefault(); mudo(); } });
$("#llamar").onclick=()=>{ const c=app.canal(); if(!c) return; L?.canal===c?colgar():unirse(c); };
return {pedirMicro,dispositivos,unirse,colgar,pintar,revisar,mensajeNuevo,mensajeCambiado,barra,canal:()=>L?.canal||null};
}
