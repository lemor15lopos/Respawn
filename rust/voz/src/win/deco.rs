//! Descodifica H.264 en la tarjeta gráfica (Media Foundation).
use super::gpu::{Gpu, Tam};
use std::sync::Arc;
use windows::{
    core::{Error, Interface, Result},
    Win32::{
        Graphics::Direct3D11::ID3D11Texture2D,
        Media::MediaFoundation::*,
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
    },
};

pub struct Deco {
    g: Arc<Gpu>,
    mft: IMFTransform,
    tam: Tam,
    n: i64,
}
/// Imagen descodificada: NV12, en uno de los trozos de la textura.
pub struct Cara {
    pub t: ID3D11Texture2D,
    pub trozo: u32,
    pub tam: Tam,
    _muestra: IMFSample,
}
// SAFETY: objetos de Media Foundation y D3D11 libres de hilo.
unsafe impl Send for Cara {}

impl Deco {
    pub fn new(g: &Arc<Gpu>) -> Result<Self> {
        super::gpu::hilo();
        // SAFETY: llamadas COM con objetos propios; el gestor vive en `g`, que se guarda.
        unsafe {
            let mft: IMFTransform = CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER)?;
            let at = mft.GetAttributes()?;
            if at.GetUINT32(&MF_SA_D3D11_AWARE).unwrap_or(0) == 0 {
                return Err(Error::empty());
            }
            let _ = at.SetUINT32(&MF_LOW_LATENCY, 1);
            if let Ok(api) = mft.cast::<ICodecAPI>() {
                let _ = api.SetValue(&CODECAPI_AVLowLatencyMode, &1u32.into());
            }
            mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, g.gestor.as_raw() as usize)?;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            mft.SetInputType(0, &t, 0)?;
            let mut d = Self { g: g.clone(), mft, tam: (0, 0), n: 0 };
            d.formato()?;
            d.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            d.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(d)
        }
    }
    fn formato(&mut self) -> Result<()> {
        // SAFETY: consulta y elige uno de los formatos que ofrece.
        unsafe {
            for i in 0.. {
                let t = self.mft.GetOutputAvailableType(0, i)?;
                if t.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_NV12 {
                    continue;
                }
                self.mft.SetOutputType(0, &t, 0)?;
                let s = t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                self.tam = ((s >> 32) as u32, s as u32);
                let mut a = [0u8; size_of::<MFVideoArea>()];
                if t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut a, None).is_ok() {
                    let a: MFVideoArea = std::ptr::read_unaligned(a.as_ptr().cast());
                    if a.Area.cx > 0 && a.Area.cy > 0 {
                        self.tam = (a.Area.cx as u32, a.Area.cy as u32);
                    }
                }
                return Ok(());
            }
        }
        Err(Error::empty())
    }
    /// Da la última imagen lista, si hay alguna.
    pub fn pasar(&mut self, b: &[u8]) -> Result<Option<Cara>> {
        // SAFETY: el búfer se crea con el tamaño justo y se rellena antes de soltarlo.
        let m = unsafe {
            let c = MFCreateMemoryBuffer(b.len() as u32)?;
            let mut p = std::ptr::null_mut();
            c.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            c.Unlock()?;
            c.SetCurrentLength(b.len() as u32)?;
            let m = MFCreateSample()?;
            m.AddBuffer(&c)?;
            m.SetSampleTime(self.n * 166_667)?;
            m.SetSampleDuration(166_667)?;
            m
        };
        self.n += 1;
        let mut ultima = None;
        // SAFETY: muestra propia.
        if let Err(e) = unsafe { self.mft.ProcessInput(0, &m, 0) } {
            if e.code() != MF_E_NOTACCEPTING {
                return Err(e);
            }
            while let Some(c) = self.salida()? {
                ultima = Some(c);
            }
            // SAFETY: muestra propia.
            unsafe { self.mft.ProcessInput(0, &m, 0)? };
        }
        while let Some(c) = self.salida()? {
            ultima = Some(c);
        }
        Ok(ultima)
    }
    fn salida(&mut self) -> Result<Option<Cara>> {
        // SAFETY: con la tarjeta gráfica las muestras las pone el descodificador; se suelta lo que devuelva.
        unsafe {
            loop {
                let mut o = [MFT_OUTPUT_DATA_BUFFER::default()];
                let mut estado = 0;
                let r = self.mft.ProcessOutput(0, &mut o, &mut estado);
                let (m, _) = (std::mem::take(&mut *o[0].pSample), std::mem::take(&mut *o[0].pEvents));
                match r {
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.formato()?,
                    Err(e) => return Err(e),
                    Ok(()) => {
                        let m = m.ok_or_else(Error::empty)?;
                        let b: IMFDXGIBuffer = m.GetBufferByIndex(0)?.cast()?;
                        let mut t: Option<ID3D11Texture2D> = None;
                        b.GetResource(&ID3D11Texture2D::IID, (&raw mut t).cast())?;
                        return Ok(Some(Cara { t: t.ok_or_else(Error::empty)?, trozo: b.GetSubresourceIndex()?, tam: self.tam, _muestra: m }));
                    }
                }
            }
        }
    }
}
impl Drop for Deco {
    fn drop(&mut self) {
        // SAFETY: último uso.
        unsafe {
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, 0);
        }
        let _ = &self.g;
    }
}
