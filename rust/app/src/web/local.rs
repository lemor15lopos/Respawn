//! Lo que solo importa a la página: qué está abierto y qué se está tocando.
use crate::Fila;
use slint::{ModelRc, Prop, SharedString};
use std::cell::Cell;

pub struct Local {
    pub abierta: Prop<bool>,
    pub gente: Prop<bool>,
    pub emojis: Prop<bool>,
    pub emoji: Prop<SharedString>,
    pub sug: Prop<ModelRc<Fila>>,
    pub cual: Prop<i32>,
    pub movida: Cell<bool>,
    pub crear: Prop<bool>,
    pub espera: Prop<bool>,
    pub pegado: Prop<bool>,
    pub medios: Prop<i32>,
    pub sitio: Prop<SharedString>,
    pub ajuste: Prop<SharedString>,
    pub sitio_n: Prop<i32>,
    pub ancho: Prop<i32>,
    pub completa: Prop<bool>,
    pub x: Cell<f64>,
    pub y: Cell<f64>,
    pub canal: Prop<SharedString>,
    pub alto: Cell<i32>,
    pub borroso: Prop<u32>,
    pub asomado: Prop<bool>,
}
thread_local!(static L: &'static Local = Box::leak(Box::new(Local {
    abierta: Prop::new(true), gente: Prop::new(true), emojis: Prop::new(false), emoji: Prop::new(Default::default()), sug: Prop::new(Default::default()), cual: Prop::new(0), movida: Cell::new(false), crear: Prop::new(false), espera: Prop::new(false),
    pegado: Prop::new(true), medios: Prop::new(0), sitio: Prop::new(Default::default()), ajuste: Prop::new(Default::default()), sitio_n: Prop::new(0), ancho: Prop::new(1200), completa: Prop::new(false), x: Cell::new(0.0), y: Cell::new(0.0), canal: Prop::new(Default::default()), alto: Cell::new(0), borroso: Prop::new(0), asomado: Prop::new(false),
})));
pub fn l() -> &'static Local {
    L.with(|l| *l)
}
