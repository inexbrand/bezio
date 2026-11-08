//! Live co-editing in the browser: the room's WebSocket, and the name kept in `localStorage`.

use std::cell::RefCell;
use std::rc::Rc;

use vectorcraft_ui_egui::live::{LiveService, LiveSocket, SocketEvent};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

/// Where the name is kept.
const NAME_KEY: &str = "vectorcraft-live/name";

/// The live service for an app running in `ctx`.
pub fn service(ctx: egui::Context) -> LiveService {
    LiveService {
        connect: Box::new(move |url: &str| match Socket::open(url, ctx.clone()) {
            Ok(s) => Some(Box::new(s) as Box<dyn LiveSocket>),
            Err(e) => {
                log::warn!("live: can't open {url}: {e}");
                None
            }
        }),
        name: storage().and_then(|s| s.get_item(NAME_KEY).ok().flatten()),
        save_name: Box::new(|name: &str| {
            if let Some(s) = storage()
                && s.set_item(NAME_KEY, name).is_err()
            {
                log::warn!("live: the name isn't remembered");
            }
        }),
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

type Inbox = Rc<RefCell<Vec<SocketEvent>>>;

/// A browser WebSocket; what it receives waits in `inbox` for the next frame.
struct Socket {
    ws: web_sys::WebSocket,
    inbox: Inbox,
    _on_open: Closure<dyn FnMut(web_sys::Event)>,
    _on_message: Closure<dyn FnMut(web_sys::MessageEvent)>,
    _on_close: Closure<dyn FnMut(web_sys::CloseEvent)>,
}

impl Socket {
    fn open(url: &str, ctx: egui::Context) -> Result<Socket, String> {
        let ws = web_sys::WebSocket::new(url).map_err(|e| format!("{e:?}"))?;
        let inbox: Inbox = Rc::default();
        let push = |inbox: &Inbox, ctx: &egui::Context| {
            let (inbox, ctx) = (inbox.clone(), ctx.clone());
            move |e: SocketEvent| {
                inbox.borrow_mut().push(e);
                ctx.request_repaint();
            }
        };
        let on_open = {
            let push = push(&inbox, &ctx);
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_| push(SocketEvent::Open))
        };
        let on_message = {
            let push = push(&inbox, &ctx);
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
                if let Some(text) = e.data().as_string() {
                    push(SocketEvent::Message(text));
                }
            })
        };
        let on_close = {
            let push = push(&inbox, &ctx);
            Closure::<dyn FnMut(web_sys::CloseEvent)>::new(move |e: web_sys::CloseEvent| {
                push(SocketEvent::Closed(format!("{} {}", e.code(), e.reason())))
            })
        };
        ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        Ok(Socket { ws, inbox, _on_open: on_open, _on_message: on_message, _on_close: on_close })
    }
}

impl LiveSocket for Socket {
    fn send(&mut self, text: &str) {
        if self.ws.ready_state() == web_sys::WebSocket::OPEN && self.ws.send_with_str(text).is_err() {
            log::warn!("live: a message didn't go out");
        }
    }

    fn poll(&mut self) -> Vec<SocketEvent> {
        std::mem::take(&mut *self.inbox.borrow_mut())
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.ws.set_onopen(None);
        self.ws.set_onmessage(None);
        self.ws.set_onclose(None);
        // Closing a socket that is already closing does nothing.
        let _ = self.ws.close();
    }
}
