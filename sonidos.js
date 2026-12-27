// Sonidos suaves creados al momento: no hay archivos que descargar ni que guardar en memoria
const ESTILOS = {cristal:"Cristal",madera:"Madera",cuencos:"Cuencos"};
const Sonidos = (()=>{
  // parciales: [múltiplo de la nota, fuerza]; ataque lento y caída larga para que nada suene brusco
  const TIMBRES={
    cristal:{p:[[1,1],[2,.2],[3.01,.05]],a:.018,d:1.5,eco:.42},
    madera:{p:[[1,1],[3.93,.09]],a:.01,d:.65,eco:.26},
    cuencos:{p:[[1,1],[1.004,.6],[2.71,.1]],a:.07,d:2.6,eco:.5},
    manto:{p:[[1,1],[1.003,.7],[2,.12]],a:.7,d:3.4,eco:.55}}; // acorde que respira: el tono de espera al llamar
  // [nota, momento, fuerza]. Todo en la misma escala, así nunca desafinan entre sí
  const FRASES={
    mensaje:[[76,0,.7],[79,.12,.55]], mencion:[[72,0,.7],[76,.13,.7],[79,.26,.75]], enviar:[[67,0,.3]],
    entra:[[64,0,.6],[67,.12,.6],[72,.24,.6]], sale:[[72,0,.55],[67,.13,.5],[64,.26,.45]],
    silenciar:[[67,0,.45],[60,.09,.4]], activar:[[60,0,.4],[67,.09,.45]], colgar:[[67,0,.55],[64,.15,.5],[60,.3,.5]],
    entrante:[[60,0,.5],[67,.42,.45],[72,.84,.5],[76,1.26,.5],[74,1.9,.4],[67,2.4,.35]],
    saliente:[[48,0,.42],[55,.15,.34],[64,.3,.26],[71,.45,.12]]};
  const PROPIO={saliente:"manto"};
  const CADA={entrante:5200,saliente:6000};
  let c=null, salida=null, eco=null, bucle=null;
  const ajustes=()=>({volumen:50,estilo:"cristal",...guardado.leer("sonidos",{})});
  // Cadena final: filtro que quita agudos molestos, eco de sala y volumen
  function cadena(x){
    const f=x.createBiquadFilter(), e=x.createConvolver(), g=x.createGain(), n=Math.floor(x.sampleRate*2.2), b=x.createBuffer(2,n,x.sampleRate);
    for(let k=0;k<2;k++){ const d=b.getChannelData(k); let s=0; for(let i=0;i<n;i++){ s=s*.72+(Math.random()*2-1)*.28; d[i]=s*(1-i/n)**3; } }
    f.type="lowpass"; f.frequency.value=2600; f.Q.value=.3; e.buffer=b; f.connect(g); e.connect(g); g.connect(x.destination); return {entrada:f,eco:e,g};
  }
  function ctx(){
    if(!c){ c=new AudioContext(); const k=cadena(c); salida=k; eco=k.eco; }
    if(c.state==="suspended") c.resume().catch(()=>{});
    return c;
  }
  function frase(x,k,nombre,estilo,destino){
    const t=TIMBRES[PROPIO[nombre]||estilo]||TIMBRES.cristal, hoja=destino||k.entrada, ya=x.currentTime+.02;
    for(const [n,m,v] of FRASES[nombre]){
      const base=440*2**((n-69)/12), i=ya+m;
      for(const [mul,fz] of t.p){
        const o=x.createOscillator(), g=x.createGain(), d=t.d/Math.sqrt(mul); o.frequency.value=base*mul;
        g.gain.setValueAtTime(0,i); g.gain.linearRampToValueAtTime(v*fz*.2,i+t.a); g.gain.setTargetAtTime(0,i+t.a,d/4);
        const w=x.createGain(); w.gain.value=t.eco; o.connect(g); g.connect(hoja); g.connect(w); w.connect(destino?destino.eco:k.eco); o.start(i); o.stop(i+t.a+d*1.6);
      }
    }
  }
  function tocar(nombre,forzar){
    const llamada=!["mensaje","mencion","enviar"].includes(nombre);
    if(!forzar && guardado.leer(llamada?"sonidoLlamadas":"sonido",true)===false) return;
    try{ const a=ajustes(), x=ctx(); salida.g.gain.setTargetAtTime((a.volumen/100)**1.6*1.5,x.currentTime,.01); frase(x,salida,nombre,a.estilo); }catch{}
  }
  function repetir(nombre){
    parar(); if(guardado.leer("sonidoLlamadas",true)===false) return;
    try{
      const a=ajustes(), x=ctx(), g=x.createGain(), w=x.createGain(); salida.g.gain.value=(a.volumen/100)**1.6*1.5;
      g.connect(salida.entrada); w.connect(salida.eco); g.eco=w; let veces=0;
      const toque=()=>{ const f=nombre==="entrante"?Math.min(1,.4+.2*veces++):1; g.gain.setTargetAtTime(f,x.currentTime,.05); w.gain.setTargetAtTime(f,x.currentTime,.05); frase(x,salida,nombre,a.estilo,g); }; // el timbre empieza bajito
      g.gain.value=w.gain.value=nombre==="entrante"?.4:1; toque(); bucle={g,w,r:setInterval(toque,CADA[nombre])};
    }catch{}
  }
  function parar(){ if(!bucle) return; const {g,w,r}=bucle; bucle=null; clearInterval(r); for(const n of [g,w]) n.gain.setTargetAtTime(0,c.currentTime,.18); setTimeout(()=>{ g.disconnect(); w.disconnect(); },1600); }
  return {ctx,tocar,repetir,parar,ajustes,cambiar:x=>guardado.poner("sonidos",{...ajustes(),...x}),nombres:Object.keys(FRASES),_probar:(x,n,e)=>{ const k=cadena(x); k.g.gain.value=1.5; frase(x,k,n,e); }};
})();
