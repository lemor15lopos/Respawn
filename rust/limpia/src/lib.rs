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

/// Redondea los picos en vez de cortarlos: al 400 % la voz no chirría.
pub fn limitar(s: f32) -> f32 {
    let a = s.abs();
    if a <= 0.8 { s } else { s.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) }
}

/// Sube despacio a quien se oye bajo y baja deprisa a quien se oye fuerte.
pub struct Igual {
    fuerza: f32,
}
impl Default for Igual {
    fn default() -> Self {
        Self { fuerza: 1.0 }
    }
}
impl Igual {
    pub fn pasar(&mut self, x: &mut [f32]) {
        let r = (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
        if r > 0.006 {
            let meta = (0.1 / r).clamp(0.5, 5.0);
            self.fuerza += (meta - self.fuerza) * if meta < self.fuerza { 0.04 } else { 0.004 };
        }
        x.iter_mut().for_each(|s| *s = limitar(*s * self.fuerza));
    }
}

/// Lo que hace el navegador con el micrófono, que llega en trozos de cualquier tamaño.
#[cfg(any(test, target_arch = "wasm32"))]
struct Filtro {
    limpia: Limpia,
    igual: Igual,
    aisla: bool,
    /// Volumen que hay que superar para que se oiga; se sigue oyendo un cuarto de segundo más.
    umbral: f32,
    abierta: usize,
    ganancia: f32,
    trama: [f32; PASO],
    n: usize,
    bloque: [f32; 4096],
}
#[cfg(any(test, target_arch = "wasm32"))]
impl Filtro {
    const fn vacio(limpia: Limpia) -> Self {
        Self { limpia, igual: Igual { fuerza: 1.0 }, aisla: false, umbral: 0.0, abierta: 0, ganancia: 0.0, trama: [0.0; PASO], n: 0, bloque: [0.0; 4096] }
    }
    fn mover(&mut self, n: usize) {
        let x = &mut self.bloque[..n.min(4096)];
        if self.aisla {
            for s in x.iter_mut() {
                std::mem::swap(s, &mut self.trama[self.n]);
                self.n += 1;
                if self.n == PASO {
                    self.n = 0;
                    self.limpia.pasar(&mut self.trama, Modo::Voz);
                    self.igual.pasar(&mut self.trama);
                }
            }
        }
        if x.iter().any(|s| s.abs() >= self.umbral) {
            self.abierta = PASO * 25;
        }
        let paso = if self.abierta > 0 { 1.0 } else { -1.0 } / 240.0;
        self.abierta = self.abierta.saturating_sub(x.len());
        for s in x {
            self.ganancia = (self.ganancia + paso).clamp(0.0, 1.0);
            *s *= self.ganancia;
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use std::cell::RefCell;
    thread_local!(static F: RefCell<Filtro> = RefCell::new(Filtro::vacio(Limpia::default())));

    #[no_mangle]
    pub extern "C" fn ajustar(modo: u32, umbral: f32) {
        F.with_borrow_mut(|f| (f.aisla, f.umbral) = (modo == 2, umbral));
    }
    /// Donde se deja cada trozo y de donde se recoge.
    #[no_mangle]
    pub extern "C" fn bloque() -> *mut f32 {
        F.with_borrow_mut(|f| f.bloque.as_mut_ptr())
    }
    #[no_mangle]
    pub extern "C" fn mover(n: usize) {
        F.with_borrow_mut(|f| f.mover(n));
    }
    // Lo que usa la web 18, que puede seguir abierta en alguna pestaña.
    #[no_mangle]
    pub extern "C" fn trama() -> *mut f32 {
        F.with_borrow_mut(|f| f.trama.as_mut_ptr())
    }
    #[no_mangle]
    pub extern "C" fn pasar() {
        F.with_borrow_mut(|f| f.limpia.pasar(&mut f.trama, Modo::Voz));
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
    fn mover(f: &mut Filtro, n: usize, s: impl Fn(usize) -> f32) -> f32 {
        (0..n).map(|i| {
            f.bloque[..128].fill(s(i));
            f.mover(128);
            f.bloque[..128].iter().fold(0f32, |a, b| a.max(b.abs()))
        }).last().unwrap()
    }
    #[test]
    fn la_puerta_se_abre_y_se_cierra() {
        let mut f = Filtro::vacio(Limpia::default());
        f.umbral = 0.1;
        assert_eq!(mover(&mut f, 50, |_| 0.09), 0.0);
        assert_eq!(mover(&mut f, 4, |_| 0.2), 0.2);
        assert_eq!(mover(&mut f, 80, |_| 0.09), 0.09);
        assert_eq!(mover(&mut f, 40, |_| 0.09), 0.0);
        f.umbral = 0.0;
        assert_eq!(mover(&mut f, 4, |_| 0.01), 0.01);
    }
    #[test]
    fn aislar_a_trozos_es_lo_mismo_que_por_tramas() {
        let x: Vec<f32> = (0..PASO * 128).map(|i| (i as f32 * 0.05).sin() * (i as f32 * 0.0004).sin() * 0.3).collect();
        let mut f = Filtro::vacio(Limpia::default());
        f.aisla = true;
        let mut y = vec![];
        for t in x.chunks_exact(128) {
            f.bloque[..128].copy_from_slice(t);
            f.mover(128);
            y.extend_from_slice(&f.bloque[..128]);
        }
        let (mut l, mut g, mut z) = (Limpia::default(), Igual::default(), vec![0.0; PASO]);
        for t in x.chunks_exact(PASO) {
            let mut t = t.to_vec();
            l.pasar(&mut t, Modo::Voz);
            g.pasar(&mut t);
            z.extend(t);
        }
        assert!(y[240..].iter().zip(&z[240..]).all(|(a, b)| a == b));
    }
    #[test]
    fn iguala_el_volumen() {
        for (de, a) in [(0.02, 0.05..0.12), (0.5, 0.2..0.36)] {
            let (mut g, mut p) = (Igual::default(), 0f32);
            for _ in 0..1000 {
                let mut x: Vec<f32> = (0..PASO).map(|i| (i as f32 * 0.0576).sin() * de).collect();
                g.pasar(&mut x);
                p = x.iter().fold(0.0, |a, b| a.max(b.abs()));
            }
            assert!(a.contains(&p), "{de} -> {p}");
        }
        assert!(limitar(3.0) <= 1.0 && limitar(-3.0) >= -1.0 && limitar(0.5) == 0.5);
    }
}
