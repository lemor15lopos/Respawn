// Red primero; si no hay internet, usa la copia guardada de la interfaz
const CACHE="respawn-15";
self.addEventListener("activate",e=>e.waitUntil(caches.keys().then(k=>Promise.all(k.filter(x=>x.startsWith("respawn")&&x!==CACHE).map(x=>caches.delete(x))))));
self.addEventListener("fetch",e=>{
  if(e.request.method!=="GET" || new URL(e.request.url).origin!==location.origin) return;
  e.respondWith(fetch(e.request).then(r=>{
    if(r.ok){ const c=r.clone(); e.waitUntil(caches.open(CACHE).then(x=>x.put(e.request,c))); }
    return r;
  }).catch(async()=>await caches.match(e.request)||Response.error()));
});
// Al pulsar un aviso se abre la app en ese chat
self.addEventListener("notificationclick",e=>{
  e.notification.close();
  const canal=e.notification.data?.canal;
  e.waitUntil(self.clients.matchAll({type:"window",includeUncontrolled:true}).then(async v=>{
    if(!v.length) return self.clients.openWindow("./");
    await v[0].focus(); v[0].postMessage({canal});
  }));
});
