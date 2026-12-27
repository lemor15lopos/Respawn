// Iconos (trazos SVG propios) y emojis del selector
const TRAZOS = {
  bot:'<rect x="4" y="8" width="16" height="11" rx="4"/><path d="M12 8V4M9 13v1.500M15 13v1.500M2 12.500v3M22 12.500v3"/>',
  plegar:'<path d="M6 9.500l6 6 6-6"/>',
  escudo:'<path d="M12 3l7 3v5c0 4.500-3 8-7 10-4-2-7-5.500-7-10V6z"/>',
  prohibido:'<circle cx="12" cy="12" r="8.500"/><path d="M6 6l12 12"/>',
  salir:'<path d="M10 4H5v16h5M15 8l4 4-4 4M19 12H9"/>',
  izquierda:'<path d="M14.500 6l-6 6 6 6"/>', derecha:'<path d="M9.500 6l6 6-6 6"/>', arriba:'<path d="M12 19V5M6 11l6-6 6 6"/>',
  ojo:'<path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
  "ojo-no":'<path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12zM4 4l16 16"/><circle cx="12" cy="12" r="3"/>',
  rayo:'<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>',
  tocar:'<path fill="currentColor" stroke-width="1" d="M8 5v14l11-7z"/>',
  pausa:'<path fill="currentColor" stroke-width="1" d="M7 5h3.500v14H7zM13.500 5H17v14h-3.500z"/>',
  reaccion:'<path d="M20.500 11a8.500 8.500 0 1 1-7.500-7.400M8.500 14.500c1.800 2.200 5 2.200 6.800 0M9 9.500h.01M14.500 9.500h.01M19 2.500v6M16 5.500h6"/>',
  ampliar:'<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  reducir:'<path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"/>',
  chat:'<path d="M4 5h16v11H10l-4.500 4v-4H4z"/>',
  invitar:'<circle cx="10" cy="8" r="3.500"/><path d="M3.500 20c.5-4 3-6 6.500-6 1.500 0 2.800.4 3.800 1.100M18 14v6M15 17h6"/>',
  telefono:'<path d="M5 4h4l1.500 4.500L8 10.500a12 12 0 0 0 5.500 5.500l2-2.500L20 15v4a1.500 1.500 0 0 1-1.500 1.500C10.500 20.500 3.500 13.500 3.500 5.500A1.500 1.500 0 0 1 5 4z"/>',
  colgar:'<path d="M3 13.500c5-5 13-5 18 0l-2 3.500-4-1.500v-3a12 12 0 0 0-6 0v3L5 17z"/>',
  video:'<rect x="3" y="6" width="12" height="12" rx="2"/><path d="m15 11 6-3.500v9L15 13"/>',
  voz:'<path d="M4 10v4h3l5 4V6L7 10zM15.500 9a4.500 4.500 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11"/>',
  cascos:'<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3.500" y="14" width="4" height="6" rx="1.500"/><rect x="16.500" y="14" width="4" height="6" rx="1.500"/>',
  "cascos-no":'<path d="M4 15v-3a8 8 0 0 1 16 0v3M3 3l18 18"/><rect x="3.500" y="14" width="4" height="6" rx="1.500"/><rect x="16.500" y="14" width="4" height="6" rx="1.500"/>',
  "micro-no":'<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21M3 3l18 18"/>',
  amigos:'<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20c.5-4 3-6 6.500-6s6 2 6.500 6M16 4.800a3.500 3.500 0 0 1 0 6.400M18 14.500c2 .8 3.200 2.700 3.500 5.500"/>',
  mas:'<path d="M12 5v14M5 12h14"/>',
  paleta:'<path d="M12 3a9 9 0 1 0 0 18c1.500 0 2-1 2-2 0-1.500-1-1.700-1-3 0-1 .8-1.700 2-1.700h2.500c2 0 3.500-1.500 3.500-3.500C21 6.500 17 3 12 3z"/><path d="M7.500 12h.01M9.500 7.800h.01M14.500 7.800h.01"/>',
  campana:'<path d="M6 16V11a6 6 0 0 1 12 0v5l1.500 2h-15zM10 21h4"/>',
  silencio:'<path d="M6 16V11a6 6 0 0 1 9.500-4.900M18 11v5l1.500 2H8M10 21h4M4 3l16 18"/>',
  menu:'<path d="M4 7h16M4 12h16M4 17h16"/>',
  buscar:'<circle cx="11" cy="11" r="6.500"/><path d="m16 16 4.500 4.500"/>',
  fijar:'<path d="M9 3h6l-1 6 4 4v2H6v-2l4-4zM12 15v6"/>',
  clip:'<path d="m20 11-8.500 8.500a5 5 0 0 1-7-7L13 4a3.500 3.500 0 0 1 5 5l-8.500 8.500a1.800 1.800 0 0 1-2.500-2.500L14.500 7.500"/>',
  pantalla:'<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M9 20h6M12 16v4"/>',
  micro:'<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21"/>',
  parar:'<rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor"/>',
  cara:'<circle cx="12" cy="12" r="9"/><path d="M8.500 14.500c1.800 2.300 5.200 2.300 7 0M9 9.500h.01M15 9.500h.01"/>',
  enviar:'<path d="M4 4.500 21 12 4 19.500 6.500 12zM6.500 12H13"/>',
  responder:'<path d="M9 6 3.500 11.500 9 17M4 11.500h9c4 0 7 2 7.500 6.500"/>',
  copiar:'<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
  editar:'<path d="m4 20 1-4.500L16 4.500l3.500 3.500L8.500 19zM13.500 7l3.500 3.500"/>',
  borrar:'<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"/>',
  ajustes:'<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  cerrar:'<path d="m6 6 12 12M18 6 6 18"/>',
  abajo:'<path d="M12 5v14M6 13l6 6 6-6"/>',
  si:'<path d="m5 12.500 4.500 4.500L19 7"/>',
  almohadilla:'<path d="M9.500 4 7.500 20M16.500 4l-2 16M4.500 9h16M3.500 15h16"/>',
  candado:'<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  altavoz:'<path d="M4 10v4h3l8 4.500v-13L7 10zM18.500 9.500v5"/>',
  archivo:'<path d="M6 3h8l4 4v14H6zM14 3v4h4"/>'
};
// Solo recibe claves de TRAZOS, nunca texto de usuarios
function icono(n){
  const s=document.createElementNS("http://www.w3.org/2000/svg","svg");
  s.setAttribute("viewBox","0 0 24 24"); s.setAttribute("class","ico"); s.setAttribute("aria-hidden","true");
  s.innerHTML=TRAZOS[n]||""; return s;
}

const EMOJIS = Object.entries({
  "Caras":"😀 sonrisa,😁 dientes,😂 risa,🤣 carcajada,😅 sudor,😊 feliz,😇 angel,🙂 bien,😉 guiño,😍 enamorado,🥰 cariño,😘 beso,😋 rico,😜 broma,🤪 loco,😎 gafas,🤓 empollon,🥳 fiesta,😏 picaro,😐 neutro,🙄 ojos,😬 mueca,🤔 pensar,🤨 ceja,😴 dormir,🥱 bostezo,😢 triste,😭 llorar,😤 bufido,😡 enfado,🤬 insulto,😱 grito,😳 rojo,🥶 frio,🥵 calor,🤯 mente,😵 mareo,🤢 asco,🤮 vomito,🤡 payaso,💀 calavera,👻 fantasma,👽 alien,🤖 robot,💩 caca,🫠 derretido,🫡 saludo,🥺 porfa",
  "Gestos":"👍 vale,👎 mal,👏 aplauso,🙌 manos,🙏 gracias,🤝 trato,👋 hola,✌️ paz,🤞 suerte,🤘 rock,👌 perfecto,🤌 italiano,👀 mirar,💪 fuerza,🫶 amor,🖐️ cinco,👉 derecha,👈 izquierda,👆 arriba,👇 abajo,🤷 nose,🤦 facepalm",
  "Juego":"🎮 mando,🕹️ joystick,🏆 trofeo,🥇 oro,🥈 plata,🥉 bronce,🎯 diana,🎲 dado,⚔️ espadas,🛡️ escudo,🏹 arco,💣 bomba,🔫 pistola,🧨 petardo,👑 corona,💎 diamante,🗝️ llave,🗺️ mapa,🐉 dragon,🧟 zombi,🧙 mago,🥷 ninja,🚀 cohete,🏎️ coche,⚽ futbol,🏀 baloncesto",
  "Símbolos":"❤️ corazon,🧡 naranja,💛 amarillo,💚 verde,💙 azul,💜 morado,🖤 negro,💔 roto,🔥 fuego,✨ brillo,⭐ estrella,⚡ rayo,💥 explosion,💯 cien,✅ hecho,❌ no,❓ duda,❗ ojo,⚠️ aviso,💤 zzz,🎉 celebrar,🎂 tarta,🎁 regalo,🎵 musica,🍕 pizza,🍔 hamburguesa,🍟 patatas,🍿 palomitas,☕ cafe,🍺 cerveza,🌙 luna,☀️ sol,🌈 arcoiris,🐶 perro,🐱 gato,🐸 rana"
}).flatMap(([grupo,t])=>t.split(",").map(x=>{ const i=x.indexOf(" "); return {grupo,e:x.slice(0,i),n:x.slice(i+1)}; }));
const llano = t => t.normalize("NFD").replace(/\p{M}/gu,"").toLowerCase();
