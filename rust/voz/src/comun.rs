//! Lo que comparten el programa y la web.
use serde_json::Value;

pub const HZ: u32 = 48_000;

#[derive(Debug)]
pub enum Aviso {
    Senal { para: String, datos: Value },
    Estado { ses: String, unido: bool },
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Que {
    Cam,
    Pan,
}
#[derive(Clone, Copy)]
pub struct Calidad {
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    pub bits: u32,
    /// Prioridad a la fluidez; si no, a la nitidez.
    pub fluida: bool,
}
impl Default for Calidad {
    fn default() -> Self {
        Self { ancho: 1920, alto: 1080, fps: 30, bits: 5_000_000, fluida: true }
    }
}

/// Cambia la frecuencia de un sonido que llega a trozos.
pub struct Cambio {
    paso: f64,
    pos: f64,
    antes: f32,
}
impl Cambio {
    pub fn new(de: u32, a: u32) -> Self {
        Self { paso: de as f64 / a as f64, pos: 0.0, antes: 0.0 }
    }
    pub fn pasar(&mut self, x: f32, mut sale: impl FnMut(f32)) {
        while self.pos < 1.0 {
            sale(self.antes + (x - self.antes) * self.pos as f32);
            self.pos += self.paso;
        }
        self.pos -= 1.0;
        self.antes = x;
    }
}
