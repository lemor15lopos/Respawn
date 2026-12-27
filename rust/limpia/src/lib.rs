use std::collections::VecDeque;

pub const PASO: usize = 480;
const ADELANTO: usize = 3;
const AGUANTE: u32 = 20;
const FRACCION: f32 = 0.32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    Nada,
    Ruido,
    Voz,
}
impl From<u32> for Modo {
    fn from(n: u32) -> Self {
        [Modo::Nada, Modo::Ruido, Modo::Voz][n.min(2) as usize]
    }
}

/// Quita el ruido y, en modo `Voz`, calla las voces más lejanas que la de quien habla.
pub struct Limpia {
    red: Box<nnnoiseless::DenoiseState<'static>>,
    cola: VecDeque<[f32; PASO]>,
    fuerza: f32,
    mia: f32,
    abierta: u32,
    ganancia: f32,
}
impl Default for Limpia {
    fn default() -> Self {
        Self { red: nnnoiseless::DenoiseState::new(), cola: VecDeque::new(), fuerza: 0.0, mia: 0.02, abierta: 0, ganancia: 0.0 }
    }
}
impl Limpia {
    /// `x`: 10 ms a 48 kHz, entre -1 y 1.
    pub fn pasar(&mut self, x: &mut [f32], modo: Modo) {
        if modo != Modo::Voz {
            self.cola.clear();
        }
        if modo == Modo::Nada {
            return;
        }
        let mut y = [0.0; PASO];
        y.iter_mut().zip(&*x).for_each(|(y, s)| *y = s * 32767.0);
        let voz = self.red.process_frame(x, &y);
        x.iter_mut().for_each(|s| *s = (*s / 32767.0).clamp(-1.0, 1.0));
        if modo == Modo::Voz {
            self.aislar(x, voz);
        }
    }
    fn aislar(&mut self, x: &mut [f32], voz: f32) {
        let r = (x.iter().map(|s| s * s).sum::<f32>() / PASO as f32).sqrt();
        self.fuerza = r.max(self.fuerza * 0.9);
        let umbral = self.mia * FRACCION;
        if (voz > 0.5 && self.fuerza > umbral) || (self.abierta > 0 && voz > 0.3 && self.fuerza > umbral * 0.7) {
            self.abierta = AGUANTE;
        } else {
            self.abierta = self.abierta.saturating_sub(1);
        }
        if voz > 0.5 {
            if self.fuerza > self.mia {
                self.mia += (self.fuerza - self.mia) * 0.05;
            } else {
                self.mia *= if self.abierta == AGUANTE { 0.999 } else { 0.9997 };
            }
            self.mia = self.mia.max(0.008);
        }
        let mut t = [0.0; PASO];
        t.copy_from_slice(x);
        self.cola.push_back(t);
        if self.cola.len() <= ADELANTO {
            return x.fill(0.0);
        }
        let paso = if self.abierta > 0 { 1.0 } else { -0.125 } / PASO as f32;
        for (s, v) in x.iter_mut().zip(self.cola.pop_front().unwrap()) {
            self.ganancia = (self.ganancia + paso).clamp(0.0, 1.0);
            *s = v * self.ganancia;
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use std::cell::RefCell;
    thread_local!(static L: RefCell<(Limpia, [f32; PASO])> = RefCell::new((Limpia::default(), [0.0; PASO])));

    #[no_mangle]
    pub extern "C" fn trama() -> *mut f32 {
        L.with_borrow_mut(|l| l.1.as_mut_ptr())
    }
    #[no_mangle]
    pub extern "C" fn pasar() {
        L.with_borrow_mut(|(l, x)| l.pasar(x, Modo::Voz));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_silencio_sigue_en_silencio() {
        let mut l = Limpia::default();
        for _ in 0..200 {
            let mut x = [0.0; PASO];
            l.pasar(&mut x, Modo::Voz);
            assert!(x.iter().all(|s| s.abs() < 1e-3));
        }
    }
    #[test]
    fn sin_nada_no_se_toca() {
        let mut x = [0.3; PASO];
        Limpia::default().pasar(&mut x, Modo::Nada);
        assert_eq!(x, [0.3; PASO]);
    }
}
