// Formato de los mensajes. Crea nodos, nunca HTML: el texto de otro usuario no puede inyectar nada.
const INLINE = /`([^`\n]+)`|\|\|([\s\S]+?)\|\||\*\*([\s\S]+?)\*\*|__([\s\S]+?)__|~~([\s\S]+?)~~|\*([^*\n]+)\*|(?<![\p{L}\p{N}_])_([^_\n]+)_(?![\p{L}\p{N}_])|(https?:\/\/[^\s<]+)|(?<![\p{L}\p{N}_.@])@([a-z0-9_]{3,20})/giu;

function enLineaTexto(t,mencion,nivel=0){
  if(nivel>5) return [t];
  const nodos=[]; let desde=0;
  const dentro=x=>enLineaTexto(x,mencion,nivel+1);
  for(const m of t.matchAll(INLINE)){
    let nodo, fin=m.index+m[0].length;
    if(m[1]) nodo=el("code",{textContent:m[1]});
    else if(m[2]){
      nodo=el("span",{className:"spoiler",title:"Pulsa para ver",tabIndex:0,role:"button"},...dentro(m[2]));
      nodo.onclick=e=>{ if(!nodo.classList.contains("visto")){ e.preventDefault(); nodo.classList.add("visto"); nodo.title=""; } };
      nodo.onkeydown=e=>{ if(e.key==="Enter") nodo.click(); };
    }
    else if(m[3]) nodo=el("strong",{},...dentro(m[3]));
    else if(m[4]) nodo=el("u",{},...dentro(m[4]));
    else if(m[5]) nodo=el("s",{},...dentro(m[5]));
    else if(m[6]||m[7]) nodo=el("em",{},...dentro(m[6]||m[7]));
    else if(m[8]){
      // La puntuación final no forma parte del enlace
      let u=m[8].replace(/[.,;:!?'"*_~|]+$/,"");
      if(u.endsWith(")") && !u.includes("(")) u=u.replace(/\)+$/,"");
      fin=m.index+u.length;
      nodo=el("a",{href:u,textContent:u,target:"_blank",rel:"noopener noreferrer"});
    }
    else nodo=mencion(m[9].toLowerCase());
    if(!nodo) continue;
    nodos.push(t.slice(desde,m.index),nodo); desde=fin;
  }
  nodos.push(t.slice(desde));
  return nodos.filter(x=>x!=="");
}
function formatear(t,mencion){
  const nodos=[];
  t.split(/```(?:[a-z0-9+#-]*\n)?([\s\S]+?)```/i).forEach((trozo,i)=>{
    if(i%2) return nodos.push(el("pre",{},el("code",{textContent:trozo.replace(/\n$/,"")})));
    // Las líneas seguidas que empiezan por "> " forman una cita
    for(const parte of trozo.split(/((?:^> .*(?:\n|$))+)/m)){
      if(!parte) continue;
      if(/^> /.test(parte)) nodos.push(el("blockquote",{},...enLineaTexto(parte.replace(/^> /gm,"").replace(/\n$/,""),mencion)));
      else nodos.push(...enLineaTexto(parte,mencion));
    }
  });
  return nodos;
}
const soloEmojis = t => /^(?:\p{Extended_Pictographic}[\u{FE0F}\u{200D}\p{Emoji_Modifier}]*\s*){1,6}$/u.test(t.trim());

/* Respuestas: van dentro del propio texto, así que no hace falta cambiar la base de datos.
   Solo se usa el número: el autor y el texto se leen del mensaje real, para que nadie falsee citas. */
const RESPUESTA = /^> ↩ @[a-z0-9_]{1,20}: [^\n]* \[#(\d+)\]\n/;
function partir(contenido){
  const m=RESPUESTA.exec(contenido||"");
  return m ? {a:m[1],prefijo:m[0],texto:contenido.slice(m[0].length)} : {a:null,prefijo:"",texto:contenido||""};
}
const resumen = m => partir(m.content).texto.replace(/\|\|[\s\S]+?\|\|/g,"▒▒▒").replace(/\s+/g," ").trim().slice(0,140) || "📎 "+(m.file_name||"Archivo");
const citar = (m,usuario) => `> ↩ @${usuario}: ${resumen(m).replace(/@/g,"").slice(0,50)} [#${m.id}]\n`;
