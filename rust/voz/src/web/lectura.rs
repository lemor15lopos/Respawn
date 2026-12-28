//! Lectura en voz alta con la voz del navegador.
use super::util::*;
use std::cell::RefCell;
use wasm_bindgen::JsCast;
use web_sys::{SpeechSynthesis, SpeechSynthesisUtterance, SpeechSynthesisVoice};

// Chrome olvida lo que nadie guarda y deja de avisar cuando acaba.
thread_local!(static COLA: RefCell<Vec<(SpeechSynthesisUtterance, [Oreja; 2])>> = const { RefCell::new(vec![]) });

/// Lee el texto cuando acabe lo anterior; vacío, se calla y olvida lo pendiente.
pub fn decir(t: &str) {
    let Ok(s) = ver(&ventana(), "speechSynthesis").dyn_into::<SpeechSynthesis>() else { return };
    if t.is_empty() {
        COLA.with_borrow_mut(Vec::clear);
        return s.cancel();
    }
    let Ok(u) = SpeechSynthesisUtterance::new_with_text(t) else { return };
    let voces: Vec<SpeechSynthesisVoice> = s.get_voices().iter().map(JsCast::unchecked_into).collect();
    let es = |v: &&SpeechSynthesisVoice| v.lang().starts_with("es");
    u.set_lang("es-ES");
    u.set_voice(voces.iter().filter(es).max_by_key(|v| (v.local_service(), v.lang().ends_with("ES"))));
    let fin = || lanzar(async { COLA.with_borrow_mut(|c| if !c.is_empty() { drop(c.remove(0)) }) });
    let orejas = [oir(&u, "end", move |_| fin()), oir(&u, "error", move |_| fin())];
    let cabe = COLA.with_borrow_mut(|c| {
        let cabe = c.len() < 20;
        if cabe {
            c.push((u.clone(), orejas));
        }
        cabe
    });
    if cabe {
        s.speak(&u);
    }
}
