//! Cada zona de la página se repinta sola cuando cambia algo de lo que lee, y solo se tocan los trozos distintos.
use slint::Model;
use std::{cell::RefCell, collections::HashMap};
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{Document, Element, HtmlInputElement, HtmlTemplateElement, HtmlTextAreaElement, Node};

pub type Trozos = Vec<(String, String)>;
struct Trozo {
    clave: String,
    html: String,
    el: Element,
}
struct Zona {
    el: Option<Element>,
    hay: Vec<Trozo>,
    pinta: fn() -> Trozos,
    despues: fn(),
}
thread_local! {
    static ZONAS: RefCell<Vec<Zona>> = RefCell::default();
    static MOLDE: HtmlTemplateElement = documento().create_element("template").unwrap().unchecked_into();
    static TURNO: Closure<dyn FnMut()> = Closure::new(repasar);
}
pub fn documento() -> Document {
    web_sys::window().unwrap().document().unwrap()
}
pub fn uno(sel: &str) -> Option<Element> {
    documento().query_selector(sel).ok().flatten()
}
pub fn como<T: JsCast>(sel: &str) -> Option<T> {
    uno(sel)?.dyn_into().ok()
}
fn crear(html: &str) -> Element {
    MOLDE.with(|m| {
        m.set_inner_html(html);
        m.content().first_element_child().unwrap_or_else(|| documento().create_element("i").unwrap())
    })
}
pub fn montar(l: &[(&str, fn() -> Trozos, fn())]) {
    ZONAS.set(l.iter().map(|x| Zona { el: if x.0.is_empty() { None } else { uno(x.0) }, hay: vec![], pinta: x.1, despues: x.2 }).collect());
    slint::al_ensuciar(|| {
        let v = web_sys::window().unwrap();
        // Con la pestaña tapada el navegador no pinta: basta con un aviso más lento.
        TURNO.with(|t| drop(if documento().hidden() { v.set_timeout_with_callback_and_timeout_and_arguments_0(t.as_ref().unchecked_ref(), 50) } else { v.request_animation_frame(t.as_ref().unchecked_ref()) }));
    });
    slint::ensuciar((1 << l.len()) - 1);
}
/// Repinta lo pendiente ahora mismo.
pub fn repasar() {
    for _ in 0..4 {
        let sucias = slint::recoger();
        if sucias == 0 {
            return;
        }
        let n = ZONAS.with_borrow(|z| z.len());
        for i in (0..n).filter(|i| sucias >> i & 1 == 1) {
            let (pinta, despues) = ZONAS.with_borrow(|z| (z[i].pinta, z[i].despues));
            let nuevos = slint::leyendo(i, pinta);
            ZONAS.with_borrow_mut(|z| z[i].poner(nuevos));
            slint::leyendo(i, despues);
        }
    }
}
impl Zona {
    fn poner(&mut self, nuevos: Trozos) {
        let Some(caja) = &self.el else { return };
        let mut viejos: HashMap<String, Trozo> = std::mem::take(&mut self.hay).into_iter().map(|t| (t.clave.clone(), t)).collect();
        let mut previo: Option<Element> = None;
        for (mut clave, html) in nuevos {
            while self.hay.iter().rev().take(3).any(|t| t.clave == clave) {
                clave.push('+');
            }
            let t = match viejos.remove(&clave) {
                Some(mut t) => {
                    if t.html != html {
                        t.el = cambiar(&t.el, &html);
                        t.html = html;
                    }
                    t
                }
                None => Trozo { clave, el: crear(&html), html },
            };
            let sitio = previo.as_ref().map_or_else(|| caja.first_element_child(), |p| p.next_element_sibling());
            if sitio.as_ref() != Some(&t.el) {
                let _ = caja.insert_before(&t.el, sitio.as_deref());
            }
            previo = Some(t.el.clone());
            self.hay.push(t);
        }
        viejos.into_values().for_each(|t| t.el.remove());
    }
}
fn cambiar(viejo: &Element, html: &str) -> Element {
    let nuevo = crear(html);
    if viejo.tag_name() != nuevo.tag_name() {
        let _ = viejo.replace_with_with_node_1(&nuevo);
        return nuevo;
    }
    igualar(viejo, &nuevo);
    viejo.clone()
}
fn atributos(e: &Element) -> Vec<String> {
    e.get_attribute_names().iter().filter_map(|x| x.as_string()).collect()
}
fn igualar(a: &Element, b: &Element) {
    let (de_a, de_b) = (atributos(a), atributos(b));
    let suya = b.has_attribute("data-suya");
    for k in &de_b {
        let v = b.get_attribute(k).unwrap_or_default();
        if a.get_attribute(k).as_ref() == Some(&v) || suya && k == "class" {
            continue;
        }
        let _ = a.set_attribute(k, &v);
        if k == "value" {
            if let Some(i) = a.dyn_ref::<HtmlInputElement>() {
                i.set_value(&v);
            }
        }
        if k == "checked" {
            if let Some(i) = a.dyn_ref::<HtmlInputElement>() {
                i.set_checked(true);
            }
        }
    }
    for k in de_a.iter().filter(|k| !de_b.contains(k) && *k != "data-puesto") {
        let _ = a.remove_attribute(k);
        if k == "checked" {
            if let Some(i) = a.dyn_ref::<HtmlInputElement>() {
                i.set_checked(false);
            }
        }
    }
    if b.has_attribute("data-fijo") || a.dyn_ref::<HtmlTextAreaElement>().is_some() {
        return;
    }
    let ajeno = |n: &Node| n.dyn_ref::<Element>().is_some_and(|e| e.has_attribute("data-ajeno"));
    let sigue = |mut n: Option<Node>| {
        while n.as_ref().is_some_and(ajeno) {
            n = n.and_then(|n| n.next_sibling());
        }
        n
    };
    let (mut ca, mut cb) = (sigue(a.first_child()), b.first_child());
    while let Some(nb) = cb {
        cb = nb.next_sibling();
        match ca.clone().filter(|na| mismo(na, &nb)) {
            Some(na) => {
                match (na.dyn_ref::<Element>(), nb.dyn_ref::<Element>()) {
                    (Some(x), Some(y)) => igualar(x, y),
                    _ => {
                        if na.node_value() != nb.node_value() {
                            na.set_node_value(nb.node_value().as_deref());
                        }
                    }
                }
                ca = sigue(na.next_sibling());
            }
            None => drop(a.insert_before(&nb, ca.as_ref())),
        }
    }
    while let Some(n) = ca {
        ca = sigue(n.next_sibling());
        let _ = a.remove_child(&n);
    }
}
fn mismo(a: &Node, b: &Node) -> bool {
    let clave = |n: &Node| n.dyn_ref::<Element>().and_then(|e| e.get_attribute("data-k"));
    a.node_name() == b.node_name() && clave(a) == clave(b)
}
pub fn lista<T>(m: slint::ModelRc<T>) -> Vec<T>
where
    T: Clone + PartialEq + 'static,
{
    m.iter().collect()
}
