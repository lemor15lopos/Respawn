//! La cámara, con Media Foundation.
use windows::{
    core::Interface,
    Win32::{Media::MediaFoundation::*, System::Com::CoTaskMemFree},
};

pub struct Camara {
    lector: IMFSourceReader,
    fuente: IMFMediaSource,
    tam: (usize, usize),
    paso: isize,
}
const FLUJO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
impl Camara {
    pub fn abrir() -> windows::core::Result<Self> {
        // SAFETY: llamadas COM normales en un hilo propio; los punteros devueltos por MFEnumDeviceSources se toman y se liberan aquí.
        unsafe {
            super::gpu::hilo();
            let mut a = None;
            MFCreateAttributes(&mut a, 1)?;
            let a = a.ok_or_else(windows::core::Error::empty)?;
            a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
            let (mut lista, mut n) = (std::ptr::null_mut(), 0);
            MFEnumDeviceSources(&a, &mut lista, &mut n)?;
            let camaras: Vec<Option<IMFActivate>> = (0..n as usize).map(|i| std::ptr::read(lista.add(i))).collect();
            CoTaskMemFree(Some(lista as *const _));
            let c = camaras.into_iter().flatten().next().ok_or_else(windows::core::Error::empty)?;
            let fuente: IMFMediaSource = c.ActivateObject()?;
            let mut o = None;
            MFCreateAttributes(&mut o, 1)?;
            let o = o.ok_or_else(windows::core::Error::empty)?;
            o.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            let lector = MFCreateSourceReaderFromMediaSource(&fuente, &o)?;
            let mut mejor: Option<(u64, IMFMediaType)> = None;
            for i in 0..200 {
                let Ok(t) = lector.GetNativeMediaType(FLUJO, i) else { break };
                let (Ok(s), Ok(f)) = (t.GetUINT64(&MF_MT_FRAME_SIZE), t.GetUINT64(&MF_MT_FRAME_RATE)) else { continue };
                let (w, h, fps) = ((s >> 32), s & 0xffff_ffff, (f >> 32) / (f & 0xffff_ffff).max(1));
                let nota = (w * h).abs_diff(640 * 480) + if fps < 20 { 10_000_000 } else { 0 };
                if mejor.as_ref().is_none_or(|m| nota < m.0) {
                    mejor = Some((nota, t));
                }
            }
            if let Some((_, t)) = mejor {
                lector.SetCurrentMediaType(FLUJO, None, &t)?;
            }
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            lector.SetCurrentMediaType(FLUJO, None, &t)?;
            let t = lector.GetCurrentMediaType(FLUJO)?;
            let s = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let tam = ((s >> 32) as usize, (s & 0xffff_ffff) as usize);
            let paso = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(tam.0 as isize * 4, |p| p as i32 as isize);
            Ok(Self { lector, fuente, tam, paso })
        }
    }
    pub fn foto(&mut self, b: &mut Vec<u8>) -> Option<(usize, usize)> {
        // SAFETY: Lock da un puntero válido para `n` bytes hasta Unlock, y solo se lee dentro de ese margen.
        unsafe {
            let mut m = None;
            self.lector.ReadSample(FLUJO, 0, None, None, None, Some(&mut m)).ok()?;
            let buf = m?.ConvertToContiguousBuffer().ok()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            buf.Lock(&mut p, None, Some(&mut n)).ok()?;
            let d = std::slice::from_raw_parts(p, n as usize);
            let (w, h, paso) = (self.tam.0 & !1, self.tam.1 & !1, self.paso.unsigned_abs());
            b.clear();
            for y in 0..h {
                let f = if self.paso < 0 { self.tam.1 - 1 - y } else { y } * paso;
                if let Some(l) = d.get(f..f + w * 4) {
                    b.extend_from_slice(l);
                }
            }
            let _ = buf.Unlock();
            (b.len() == w * h * 4).then_some((w, h))
        }
    }
}
impl Drop for Camara {
    fn drop(&mut self) {
        // SAFETY: apaga la cámara; no se vuelve a usar después.
        unsafe {
            let _ = self.fuente.cast::<IMFMediaSource>().and_then(|f| f.Shutdown());
        }
    }
}
