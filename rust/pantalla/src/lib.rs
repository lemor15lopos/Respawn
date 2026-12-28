//! Lo que la lógica usa de Slint, para el navegador: propiedades que avisan de qué zonas hay que repintar.
use std::{
    any::Any,
    cell::{Cell, RefCell},
    fmt,
    marker::PhantomData,
    ops::Deref,
    rc::Rc,
    sync::Arc,
};

thread_local! {
    static LEE: Cell<u64> = const { Cell::new(0) };
    static SUCIAS: Cell<u64> = const { Cell::new(0) };
    static PEDIR: RefCell<Option<Rc<dyn Fn()>>> = RefCell::default();
}
/// Mientras dura `f`, todo lo que se lea queda apuntado a esa zona.
pub fn leyendo<R>(zona: usize, f: impl FnOnce() -> R) -> R {
    let antes = LEE.replace(1 << zona);
    let r = f();
    LEE.set(antes);
    r
}
pub fn ensuciar(zonas: u64) {
    let antes = SUCIAS.get();
    SUCIAS.set(antes | zonas);
    if antes == 0 && zonas != 0 {
        if let Some(f) = PEDIR.with_borrow(|p| p.clone()) {
            f();
        }
    }
}
pub fn recoger() -> u64 {
    SUCIAS.replace(0)
}
pub fn al_ensuciar(f: impl Fn() + 'static) {
    PEDIR.set(Some(Rc::new(f)));
}

pub struct Prop<T> {
    v: RefCell<T>,
    zonas: Cell<u64>,
}
impl<T: Clone + PartialEq> Prop<T> {
    pub const fn new(v: T) -> Self {
        Self { v: RefCell::new(v), zonas: Cell::new(0) }
    }
    pub fn get(&self) -> T {
        self.zonas.set(self.zonas.get() | LEE.get());
        self.v.borrow().clone()
    }
    pub fn set(&self, v: T) {
        if *self.v.borrow() != v {
            *self.v.borrow_mut() = v;
            ensuciar(self.zonas.get());
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SharedString(Arc<str>);
impl Deref for SharedString {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl SharedString {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl fmt::Display for SharedString {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl fmt::Debug for SharedString {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}
impl From<&str> for SharedString {
    fn from(t: &str) -> Self {
        if t.is_empty() { Self::default() } else { Self(t.into()) }
    }
}
impl From<String> for SharedString {
    fn from(t: String) -> Self {
        t.as_str().into()
    }
}
impl From<&String> for SharedString {
    fn from(t: &String) -> Self {
        t.as_str().into()
    }
}
impl From<SharedString> for String {
    fn from(t: SharedString) -> Self {
        t.0.to_string()
    }
}
impl PartialEq<str> for SharedString {
    fn eq(&self, x: &str) -> bool {
        *self.0 == *x
    }
}
impl PartialEq<&str> for SharedString {
    fn eq(&self, x: &&str) -> bool {
        *self.0 == **x
    }
}
impl PartialEq<String> for SharedString {
    fn eq(&self, x: &String) -> bool {
        *self.0 == **x
    }
}
impl AsRef<str> for SharedString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}
impl Color {
    pub const fn from_argb_encoded(n: u32) -> Self {
        Self { a: (n >> 24) as u8, r: (n >> 16) as u8, g: (n >> 8) as u8, b: n as u8 }
    }
    pub const fn from_rgb_u8(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub fn with_alpha(self, a: f32) -> Self {
        Self { a: (a.clamp(0.0, 1.0) * 255.0).round() as u8, ..self }
    }
}
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)?;
        if self.a < 255 { write!(f, "{:02x}", self.a) } else { Ok(()) }
    }
}

pub struct Cuadro {
    url: String,
    ancho: u32,
    alto: u32,
}
impl Drop for Cuadro {
    fn drop(&mut self) {
        if self.url.starts_with("blob:") {
            let _ = web_sys::Url::revoke_object_url(&self.url);
        }
    }
}
/// En el navegador una imagen es su dirección: los píxeles no pasan por aquí.
#[derive(Clone)]
pub struct SharedPixelBuffer<P>(Arc<Cuadro>, PhantomData<P>);
#[derive(Clone, Copy)]
pub struct Rgba8Pixel;
impl<P> SharedPixelBuffer<P> {
    pub fn de_url(url: impl Into<String>, ancho: u32, alto: u32) -> Self {
        Self(Arc::new(Cuadro { url: url.into(), ancho, alto }), PhantomData)
    }
    /// La misma dirección con su tamaño de verdad.
    pub fn medida(self, ancho: u32, alto: u32) -> Self {
        match Arc::try_unwrap(self.0) {
            Ok(mut c) => {
                (c.ancho, c.alto) = (ancho, alto);
                Self(Arc::new(c), PhantomData)
            }
            Err(c) => Self(c, PhantomData),
        }
    }
    pub fn width(&self) -> u32 {
        self.0.ancho
    }
    pub fn height(&self) -> u32 {
        self.0.alto
    }
}
#[derive(Clone, Default)]
pub struct Image(Option<Arc<Cuadro>>);
impl PartialEq for Image {
    fn eq(&self, x: &Self) -> bool {
        self.url() == x.url()
    }
}
impl Image {
    pub fn from_rgba8(b: SharedPixelBuffer<Rgba8Pixel>) -> Self {
        Self(Some(b.0))
    }
    pub fn url(&self) -> &str {
        self.0.as_ref().map_or("", |c| &c.url)
    }
    pub fn medida(&self) -> (u32, u32) {
        self.0.as_ref().map_or((0, 0), |c| (c.ancho, c.alto))
    }
}

/// Aquí el texto con formato ya va en HTML seguro.
#[derive(Clone, Default, PartialEq)]
pub struct StyledText(pub SharedString);

pub trait Model {
    type Data;
    fn row_count(&self) -> usize;
    fn row_data(&self, i: usize) -> Option<Self::Data>;
    fn set_row_data(&self, i: usize, x: Self::Data);
    fn iter(&self) -> std::vec::IntoIter<Self::Data>;
    fn as_any(&self) -> &dyn Any;
}
pub struct VecModel<T> {
    l: RefCell<Vec<T>>,
    zonas: Cell<u64>,
}
impl<T> VecModel<T> {
    fn cambia(&self) {
        ensuciar(self.zonas.get());
    }
    fn lee(&self) {
        self.zonas.set(self.zonas.get() | LEE.get());
    }
    pub fn insert(&self, i: usize, x: T) {
        self.l.borrow_mut().insert(i, x);
        self.cambia();
    }
    pub fn remove(&self, i: usize) -> T {
        let x = self.l.borrow_mut().remove(i);
        self.cambia();
        x
    }
}
impl<T> From<Vec<T>> for VecModel<T> {
    fn from(l: Vec<T>) -> Self {
        Self { l: RefCell::new(l), zonas: Cell::new(0) }
    }
}
impl<T: Clone + PartialEq + 'static> Model for VecModel<T> {
    type Data = T;
    fn row_count(&self) -> usize {
        self.lee();
        self.l.borrow().len()
    }
    fn row_data(&self, i: usize) -> Option<T> {
        self.lee();
        self.l.borrow().get(i).cloned()
    }
    fn set_row_data(&self, i: usize, x: T) {
        let mut l = self.l.borrow_mut();
        if l.get(i).is_some_and(|v| *v != x) {
            l[i] = x;
            drop(l);
            self.cambia();
        }
    }
    fn iter(&self) -> std::vec::IntoIter<T> {
        self.lee();
        self.l.borrow().clone().into_iter()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
pub struct ModelRc<T>(Option<Rc<VecModel<T>>>);
impl<T> ModelRc<T> {
    pub fn new(m: VecModel<T>) -> Self {
        Self(Some(Rc::new(m)))
    }
}
impl<T> Clone for ModelRc<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T> Default for ModelRc<T> {
    fn default() -> Self {
        Self(None)
    }
}
impl<T> PartialEq for ModelRc<T> {
    fn eq(&self, x: &Self) -> bool {
        match (&self.0, &x.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}
impl<T: Clone + PartialEq + 'static> Model for ModelRc<T> {
    type Data = T;
    fn row_count(&self) -> usize {
        self.0.as_ref().map_or(0, |m| m.row_count())
    }
    fn row_data(&self, i: usize) -> Option<T> {
        self.0.as_ref().and_then(|m| m.row_data(i))
    }
    fn set_row_data(&self, i: usize, x: T) {
        if let Some(m) = &self.0 {
            m.set_row_data(i, x);
        }
    }
    fn iter(&self) -> std::vec::IntoIter<T> {
        self.0.as_ref().map_or_else(|| vec![].into_iter(), |m| m.iter())
    }
    fn as_any(&self) -> &dyn Any {
        self.0.as_ref().map_or(&() as &dyn Any, |m| m.as_any())
    }
}

pub trait Global {
    fn tomar() -> Self;
}
pub struct Window;
impl Window {
    pub fn set_minimized(&self, _: bool) {}
}
pub trait ComponentHandle: Default {
    fn global<G: Global>(&self) -> G {
        G::tomar()
    }
    fn window(&self) -> Window {
        Window
    }
    fn as_weak(&self) -> Weak<Self> {
        Weak(PhantomData)
    }
    fn show(&self) -> Result<(), ()>;
}
pub struct Weak<T>(PhantomData<fn() -> T>);
impl<T> Clone for Weak<T> {
    fn clone(&self) -> Self {
        Self(PhantomData)
    }
}
impl<T: ComponentHandle> Weak<T> {
    pub fn upgrade(&self) -> Option<T> {
        Some(T::default())
    }
    pub fn upgrade_in_event_loop(&self, f: impl FnOnce(T)) -> Result<(), ()> {
        Ok(f(T::default()))
    }
}
