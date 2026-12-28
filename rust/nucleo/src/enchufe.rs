//! La conexión en tiempo real: la del sistema en el programa y la del navegador en la web.
#[cfg(not(target_arch = "wasm32"))]
mod aqui {
    use futures_util::{stream::{SplitSink, SplitStream}, SinkExt, StreamExt};
    use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};
    type Tubo = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

    pub struct Sale(SplitSink<Tubo, Message>);
    pub struct Entra(SplitStream<Tubo>);
    pub async fn conectar(dir: &str) -> Option<(Sale, Entra)> {
        let (sale, entra) = connect_async(dir).await.ok()?.0.split();
        Some((Sale(sale), Entra(entra)))
    }
    impl Sale {
        pub async fn enviar(&mut self, t: String) -> bool {
            self.0.send(Message::text(t)).await.is_ok()
        }
        pub async fn cerrar(&mut self) {
            let _ = self.0.close().await;
        }
    }
    impl Entra {
        /// Nada si se ha cortado; vacío si no era texto.
        pub async fn siguiente(&mut self) -> Option<String> {
            let m = self.0.next().await?.ok()?;
            Some(m.to_text().map(Into::into).unwrap_or_default())
        }
    }
}
#[cfg(target_arch = "wasm32")]
mod aqui {
    use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    use web_sys::{MessageEvent, WebSocket};

    type Oido<T> = Closure<dyn FnMut(T)>;
    pub struct Sale(WebSocket, #[allow(dead_code)] (Oido<MessageEvent>, Oido<JsValue>, Oido<JsValue>));
    pub struct Entra(UnboundedReceiver<Option<String>>);
    pub async fn conectar(dir: &str) -> Option<(Sale, Entra)> {
        let s = WebSocket::new(dir).ok()?;
        let (tx, mut rx) = unbounded_channel();
        let (abre, cierra) = (tx.clone(), tx.clone());
        let oidos = (
            Oido::new(move |e: MessageEvent| drop(tx.send(Some(e.data().as_string().unwrap_or_default())))),
            Oido::new(move |_| drop(abre.send(Some(String::new())))),
            Oido::new(move |_| drop(cierra.send(None))),
        );
        s.set_onmessage(Some(oidos.0.as_ref().unchecked_ref()));
        s.set_onopen(Some(oidos.1.as_ref().unchecked_ref()));
        s.set_onclose(Some(oidos.2.as_ref().unchecked_ref()));
        let sale = Sale(s, oidos);
        rx.recv().await??;
        Some((sale, Entra(rx)))
    }
    impl Sale {
        pub async fn enviar(&mut self, t: String) -> bool {
            self.0.ready_state() == WebSocket::OPEN && self.0.send_with_str(&t).is_ok()
        }
        pub async fn cerrar(&mut self) {
            let _ = self.0.close();
        }
    }
    impl Drop for Sale {
        fn drop(&mut self) {
            self.0.set_onmessage(None);
            self.0.set_onopen(None);
            self.0.set_onclose(None);
            let _ = self.0.close();
        }
    }
    impl Entra {
        pub async fn siguiente(&mut self) -> Option<String> {
            self.0.recv().await?
        }
    }
}
pub use aqui::*;
