//! Sonido de lo que se comparte: el del programa de la ventana o, con una pantalla, el de todos menos el nuestro.
use super::captura::Origen;
use std::{
    mem::ManuallyDrop,
    sync::mpsc::{channel, Sender},
    time::Duration,
};
use windows::{
    core::{implement, Error, Interface, Ref, Result, HRESULT},
    Win32::{
        Media::Audio::*,
        System::{
            Com::{
                StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0},
                BLOB,
            },
            Threading::GetCurrentProcessId,
            Variant::VT_BLOB,
        },
    },
};

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Listo(Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Listo_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}
pub struct Escucha {
    cliente: IAudioClient,
    captura: IAudioCaptureClient,
}
impl Escucha {
    pub fn abrir(id: &str) -> Result<Self> {
        super::gpu::hilo();
        // SAFETY: los parámetros viven hasta que termina la activación, a la que se espera.
        unsafe {
            let suyo = Origen::de(id).and_then(Origen::programa);
            let mut p = AUDIOCLIENT_ACTIVATION_PARAMS { ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, ..Default::default() };
            p.Anonymous.ProcessLoopbackParams = AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: suyo.unwrap_or(GetCurrentProcessId()), ProcessLoopbackMode: if suyo.is_some() { PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } else { PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE } };
            let v = ManuallyDrop::new(PROPVARIANT { Anonymous: PROPVARIANT_0 { Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of_val(&p) as u32, pBlobData: (&raw mut p).cast() } } }) } });
            let (tx, rx) = channel();
            let h: IActivateAudioInterfaceCompletionHandler = Listo(tx).into();
            let o = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*v), &h)?;
            rx.recv_timeout(Duration::from_secs(3)).map_err(|_| Error::empty())?;
            let (mut r, mut u) = (HRESULT(0), None);
            o.GetActivateResult(&mut r, &mut u)?;
            r.ok()?;
            let cliente: IAudioClient = u.ok_or_else(Error::empty)?.cast()?;
            let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 192_000, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, &f, None)?;
            let captura = cliente.GetService()?;
            cliente.Start()?;
            Ok(Self { cliente, captura })
        }
    }
    /// Añade lo que haya sonado, en estéreo intercalado.
    pub fn leer(&self, a: &mut Vec<f32>) -> Result<()> {
        // SAFETY: el búfer que da GetBuffer vale hasta ReleaseBuffer y tiene n muestras de dos canales.
        unsafe {
            while self.captura.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut f) = (std::ptr::null_mut(), 0, 0);
                self.captura.GetBuffer(&mut p, &mut n, &mut f, None, None)?;
                let mudo = f & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                (0..n as usize * 2).for_each(|i| a.push(if mudo { 0.0 } else { p.cast::<i16>().add(i).read_unaligned() as f32 / 32768.0 }));
                self.captura.ReleaseBuffer(n)?;
            }
        }
        Ok(())
    }
}
impl Drop for Escucha {
    fn drop(&mut self) {
        // SAFETY: último uso.
        let _ = unsafe { self.cliente.Stop() };
    }
}
