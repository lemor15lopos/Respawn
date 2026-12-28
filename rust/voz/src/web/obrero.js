// El navegador solo deja tocar el sonido desde JavaScript: esto lo pasa por limpia.wasm o, sin él, se lo da a quien graba.
registerProcessor("respawn",class extends AudioWorkletProcessor{
  constructor({processorOptions:{limpia,ajuste}}){
    super();
    if(limpia){ this.w=new WebAssembly.Instance(new WebAssembly.Module(limpia)).exports; this.w.ajustar(...ajuste); }
    this.port.onmessage=({data:d})=>d?this.w.ajustar(...d):this.fin=true;
  }
  process([[x]],[[y]]){
    if(!this.w){ if(x) this.port.postMessage(x.slice()); return !this.fin; }
    const v=()=>this.v?.length===y.length?this.v:this.v=new Float32Array(this.w.memory.buffer,this.w.bloque(),y.length);
    x?v().set(x):v().fill(0); this.w.mover(y.length); y.set(v());
    return !this.fin;
  }
});
