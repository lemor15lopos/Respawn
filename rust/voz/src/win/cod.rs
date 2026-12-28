//! H.264 con el codificador de la tarjeta gráfica (Media Foundation).
use super::gpu::{Gpu, Tam};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use windows::{
    core::{Error, Interface, Result, GUID},
    Win32::{
        Foundation::E_FAIL,
        Graphics::Direct3D11::ID3D11Texture2D,
        Media::MediaFoundation::*,
        System::{Com::CoTaskMemFree, Variant::VARIANT},
    },
};

pub struct Cod {
    g: Arc<Gpu>,
    activa: IMFActivate,
    mft: IMFTransform,
    sucesos: IMFMediaEventGenerator,
    api: ICodecAPI,
    pub tam: Tam,
    fps: u32,
    /// Imágenes que ha pedido y aún no se le han dado.
    pide: u32,
    n: i64,
    cabecera: Vec<u8>,
}

fn codificadores() -> Vec<IMFActivate> {
    let t = |s| MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: s };
    let (mut l, mut n) = (std::ptr::null_mut(), 0);
    // SAFETY: la lista la reserva MFTEnumEx; se toman sus elementos y se libera.
    unsafe {
        if MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER, Some(&t(MFVideoFormat_NV12)), Some(&t(MFVideoFormat_H264)), &mut l, &mut n).is_err() || l.is_null() {
            return vec![];
        }
        let v = (0..n as usize).filter_map(|i| std::ptr::read(l.add(i))).collect();
        CoTaskMemFree(Some(l.cast()));
        v
    }
}
/// Si la imagen empieza por los parámetros del vídeo (SPS).
pub fn con_cabecera(b: &[u8]) -> bool {
    super::super::video::partes(b).any(|n| n.first().is_some_and(|x| x & 31 == 7))
}

impl Cod {
    pub fn new(g: &Arc<Gpu>, tam: Tam, fps: u32, bits: u32) -> Result<Self> {
        if cfg!(feature = "prueba") && std::env::var_os("SIN_COD").is_some() {
            return Err(E_FAIL.into());
        }
        let mut fallo = Error::from(E_FAIL);
        for a in codificadores() {
            match Self::con(g, a.clone(), tam, fps, bits) {
                Ok(c) => return Ok(c),
                Err(e) => {
                    // SAFETY: ya no queda nada suyo en uso.
                    let _ = unsafe { a.ShutdownObject() };
                    fallo = e;
                }
            }
        }
        Err(fallo)
    }
    fn con(g: &Arc<Gpu>, activa: IMFActivate, tam: Tam, fps: u32, bits: u32) -> Result<Self> {
        // SAFETY: llamadas COM con objetos propios; el gestor vive en `g`, que se guarda.
        unsafe {
            let mft: IMFTransform = activa.ActivateObject()?;
            let at = mft.GetAttributes()?;
            at.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
            let _ = at.SetUINT32(&MF_LOW_LATENCY, 1);
            mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, g.gestor.as_raw() as usize)?;
            let api: ICodecAPI = mft.cast()?;
            let pon = |q: &GUID, v: VARIANT| api.SetValue(q, &v);
            pon(&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_CBR.0 as u32).into())?;
            pon(&CODECAPI_AVEncCommonMeanBitRate, bits.into())?;
            let _ = pon(&CODECAPI_AVEncCommonBufferSize, (bits / 5).into());
            let _ = pon(&CODECAPI_AVLowLatencyMode, true.into());
            let _ = pon(&CODECAPI_AVEncMPVDefaultBPictureCount, 0u32.into());
            // Con menos sale tan fino que OpenH264 (la app 4.5.0) no lo entiende.
            let _ = pon(&CODECAPI_AVEncVideoMinQP, 16u32.into());
            let _ = pon(&CODECAPI_AVEncMPVGOPSize, (fps * 3600).into());
            let _ = pon(&CODECAPI_AVEncCommonQualityVsSpeed, 50u32.into());
            let tipo = |s: &GUID| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, s)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, (tam.0 as u64) << 32 | tam.1 as u64)?;
                t.SetUINT64(&MF_MT_FRAME_RATE, (fps as u64) << 32 | 1)?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT601.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            };
            let s = tipo(&MFVideoFormat_H264)?;
            s.SetUINT32(&MF_MT_AVG_BITRATE, bits)?;
            s.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_ConstrainedBase.0 as u32)?;
            if mft.SetOutputType(0, &s, 0).is_err() {
                s.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Base.0 as u32)?;
                mft.SetOutputType(0, &s, 0)?;
            }
            mft.SetInputType(0, &tipo(&MFVideoFormat_NV12)?, 0)?;
            let sucesos = mft.cast()?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Self { g: g.clone(), activa, mft, sucesos, api, tam, fps, pide: 0, n: 0, cabecera: vec![] })
        }
    }
    pub fn bits(&self, n: u32) {
        // SAFETY: valores por copia.
        unsafe {
            let _ = self.api.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &n.into());
            let _ = self.api.SetValue(&CODECAPI_AVEncCommonBufferSize, &(n / 5).into());
        }
    }
    /// Codifica una imagen NV12. Lo normal es que salga una trama por imagen, pero alguna tarjeta las retrasa.
    pub fn pasar(&mut self, t: &ID3D11Texture2D, clave: bool) -> Result<Vec<Vec<u8>>> {
        let mut sale = vec![];
        let fin = Instant::now() + Duration::from_millis(500);
        while self.pide == 0 {
            self.atender(fin, &mut sale)?;
        }
        // SAFETY: la muestra comparte la textura con el codificador, que la suelta al acabar.
        unsafe {
            if clave {
                self.api.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &1u32.into())?;
            }
            let b = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, t, 0, false)?;
            b.SetCurrentLength(self.tam.0 * self.tam.1 * 3 / 2)?;
            let m = MFCreateSample()?;
            m.AddBuffer(&b)?;
            let paso = 10_000_000 / self.fps as i64;
            m.SetSampleTime(self.n * paso)?;
            m.SetSampleDuration(paso)?;
            self.mft.ProcessInput(0, &m, 0)?;
        }
        self.n += 1;
        self.pide -= 1;
        let antes = sale.len();
        while sale.len() == antes && self.pide == 0 {
            self.atender(fin, &mut sale)?;
        }
        Ok(sale)
    }
    fn atender(&mut self, fin: Instant, sale: &mut Vec<Vec<u8>>) -> Result<()> {
        // SAFETY: solo consulta los avisos pendientes.
        let e = loop {
            match unsafe { self.sucesos.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
                Ok(e) => break e,
                Err(e) if e.code() != MF_E_NO_EVENTS_AVAILABLE || Instant::now() > fin => return Err(e),
                _ => std::thread::sleep(Duration::from_micros(400)),
            }
        };
        // SAFETY: suceso propio.
        let e = unsafe { e.GetType()? } as i32;
        if e == METransformNeedInput.0 {
            self.pide += 1;
        } else if e == METransformHaveOutput.0 {
            sale.extend(self.salida()?);
        }
        Ok(())
    }
    fn salida(&mut self) -> Result<Option<Vec<u8>>> {
        // SAFETY: la muestra la crea el codificador y se suelta aquí; el búfer bloqueado solo se lee.
        unsafe {
            let mut o = [MFT_OUTPUT_DATA_BUFFER::default()];
            let mut estado = 0;
            let r = self.mft.ProcessOutput(0, &mut o, &mut estado);
            let (m, _) = (std::mem::take(&mut *o[0].pSample), std::mem::take(&mut *o[0].pEvents));
            if let Err(e) = r {
                if e.code() != MF_E_TRANSFORM_STREAM_CHANGE {
                    return Err(e);
                }
                self.mft.SetOutputType(0, &self.mft.GetOutputAvailableType(0, 0)?, 0)?;
                return Ok(None);
            }
            let Some(m) = m else { return Ok(None) };
            let b = m.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            b.Lock(&mut p, None, Some(&mut n))?;
            let mut v = std::slice::from_raw_parts(p, n as usize).to_vec();
            b.Unlock()?;
            if m.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0 && !con_cabecera(&v) {
                if self.cabecera.is_empty() {
                    let t = self.mft.GetOutputCurrentType(0)?;
                    let mut c = vec![0; t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER)? as usize];
                    t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut c, None)?;
                    self.cabecera = c;
                }
                v.splice(..0, self.cabecera.iter().copied());
            }
            Ok(Some(v))
        }
    }
}
impl Drop for Cod {
    fn drop(&mut self) {
        // SAFETY: último uso del codificador.
        unsafe {
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, 0);
            let _ = self.activa.ShutdownObject();
        }
        let _ = &self.g;
    }
}
