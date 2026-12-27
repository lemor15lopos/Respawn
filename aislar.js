class Aislar extends AudioWorkletProcessor{
  constructor(o){
    super(); const w=this.w=new WebAssembly.Instance(o.processorOptions.modulo,{}).exports; this.p=w.trama(); this.n=0; this.sale=new Float32Array(480);
  }
  process([e],[s]){
    const x=e[0], y=s[0];
    for(let i=0;i<y.length;i++){
      if(this.n===480){ this.w.pasar(); const m=new Float32Array(this.w.memory.buffer,this.p,480); this.sale.set(m); this.n=0; }
      if(!this.n) this.m=new Float32Array(this.w.memory.buffer,this.p,480);
      y[i]=this.sale[this.n]; this.m[this.n++]=x?x[i]:0;
    }
    return true;
  }
}
registerProcessor("aislar",Aislar);
