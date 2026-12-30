//! The engine in a web page: a canvas instead of a window. `start` gives an `Engine`, whose methods are all a page needs.
//! What the mouse and the keys do is `Desk`'s, as in the window; here their events come from the browser, and wishes go to it.
use crate::desk::{Desk, Want};
use crate::field::{Key, Mods};
use crate::film::{self, Film};
use crate::graph::Graph;
use crate::panel::{Edit, Focus};
use crate::pen::{Cursor, Id};
use crate::play::Done;
use crate::stage::{Pictures, Screen, Stage};
use serde_json::{json, Value as Json};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::Future;
use std::rc::{Rc, Weak};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{ClipboardEvent, Document, DragEvent, Event, EventTarget, File, HtmlCanvasElement, HtmlElement, HtmlInputElement, HtmlTextAreaElement, InputEvent, KeyboardEvent, PointerEvent, WheelEvent, Window};
use web_time::Instant;

/// changes soon after each other are told as one, in milliseconds
const TOLD: i32 = 300;
/// with less to wait than this the next picture of the browser is taken, in milliseconds
const SOON: f64 = 40.0;
/// so far a finger may move and still be a tap, in pixels of the page; so long it may rest until it holds what lies under it
const TAP: f64 = 8.0;
const HOLDS: i32 = 350;
/// how many pictures and ticks are kept for `stats`
const KEPT: usize = 120;

fn window() -> Window {
    web_sys::window().expect("the engine runs in a page")
}
fn document() -> Document {
    window().document().unwrap()
}
fn error(text: impl AsRef<str>) -> JsValue {
    js_sys::Error::new(text.as_ref()).into()
}

/// an event that is listened to as long as this is kept
struct Listener {
    to: EventTarget,
    name: &'static str,
    done: Closure<dyn FnMut(JsValue)>,
}
impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.to.remove_event_listener_with_callback(self.name, self.done.as_ref().unchecked_ref());
    }
}
/// `setTimeout`, `requestAnimationFrame`: at most one at a time, none any more when this is gone
struct Clock {
    done: Closure<dyn FnMut()>,
    frame: bool,
    id: Option<i32>,
}
impl Clock {
    fn new(page: &Weak<Shared>, frame: bool, done: fn(&Rc<Shared>)) -> Clock {
        let page = page.clone();
        Clock { done: Closure::new(move || if let Some(p) = page.upgrade() { done(&p) }), frame, id: None }
    }
    fn set(&mut self, ms: i32) {
        self.clear();
        let done = self.done.as_ref().unchecked_ref();
        self.id = if self.frame { window().request_animation_frame(done) } else { window().set_timeout_with_callback_and_timeout_and_arguments_0(done, ms) }.ok();
    }
    fn clear(&mut self) {
        if let Some(id) = self.id.take() {
            let _ = if self.frame { window().cancel_animation_frame(id) } else { window().clear_timeout_with_handle(id); Ok(()) };
        }
    }
}
impl Drop for Clock {
    fn drop(&mut self) {
        self.clear();
    }
}

/// fingers on the screen: one does what the mouse does, two move and stretch the paper
#[derive(Clone, Copy, PartialEq)]
enum Finger {
    None,
    /// on the list, since a moment: a tap, a finger that moves the list, or one that takes hold of something
    Waits(f64, f64),
    Rolls(f64),
    Mouse,
    /// there were two
    Over,
}

struct Page {
    g: Graph,
    stage: Stage,
    /// since its button was pressed for the first time
    sound: Option<crate::sound::Sound>,
    canvas: HtmlCanvasElement,
    /// Takes the keys. A canvas alone would get neither accents nor the keyboard of a phone
    keys: HtmlTextAreaElement,
    began: Instant,
    /// at the right edge, when the list is hidden
    buttons: bool,
    /// the name of the graph's file
    name: String,
    copied: Option<String>,
    cursor: &'static str,
    /// it has a size: a frame that is hidden has none. (In a tab that isn't seen the browser asks for no pictures, and nothing else drives this)
    visible: bool,
    /// fingers on the canvas, by their numbers
    fingers: Vec<(i32, f64, f64)>,
    finger: Finger,
    /// what of the document was told last
    seen: u64,
    times: [VecDeque<f64>; 2],
    next: Clock,
    later: Clock,
    tells: Clock,
    holds: Clock,
    _listeners: Vec<Listener>,
    size: Option<(web_sys::ResizeObserver, Closure<dyn FnMut(js_sys::Array)>)>,
    /// how long reading the graph took, in milliseconds
    loaded: f64,
    /// while a film is made: the graph that is shown otherwise lies here, `g` and the stage have the film's. And since when
    film: Option<(Film, Instant)>,
}
impl Drop for Page {
    fn drop(&mut self) {
        if let Some((o, _)) = &self.size {
            o.disconnect();
        }
        self.keys.remove();
        if let Some(s) = &self.stage.screen {
            s.gpu.device.destroy();
        }
    }
}
/// None: it was stopped. The two callbacks are the page's own: called when nothing here is in use, they may call the engine
struct Shared {
    page: RefCell<Option<Page>>,
    /// which of the page's engines it is, for the callbacks that can hold nothing else
    number: u32,
    /// the way to the graphics card is being opened again
    reopens: Cell<bool>,
    changed: RefCell<Option<js_sys::Function>>,
    failed: RefCell<Option<js_sys::Function>>,
}

thread_local! {
    static COUNT: Cell<u32> = const { Cell::new(0) };
    static ALL: RefCell<Vec<Weak<Shared>>> = const { RefCell::new(vec![]) };
}
fn all() -> Vec<Rc<Shared>> {
    ALL.with_borrow_mut(|all| { all.retain(|p| p.strong_count() > 0); all.iter().filter_map(Weak::upgrade).collect() })
}
/// something is broken for good: every engine of this page says so and stops
pub fn give_up(why: &str) {
    web_sys::console::error_1(&format!("hotplot-engine: {why}").into());
    let why = why.to_string();
    spawn_local(async move {
        for p in all() {
            // (what broke in the middle of its work can't be stopped any more, but doesn't go on either)
            let page = p.page.try_borrow_mut().ok().and_then(|mut p| p.take());
            drop(page);
            if let Some(f) = p.failed.borrow_mut().take() {
                let _ = f.call1(&JsValue::NULL, &JsValue::from_str(&why));
            }
        }
    });
}

#[wasm_bindgen]
pub struct Engine {
    shared: Rc<Shared>,
}

/// Who is asked for a picture of the web that this page can't have, before `start`: a function that gets the address and promises an ImageBitmap, or null.
/// For a page inside of another one that may have it
#[wasm_bindgen]
pub fn pictures_from(f: Option<js_sys::Function>) {
    crate::pictures::from(f);
}

/// Shows a graph on a canvas, whose size the page's style decides, and takes its mouse and keys. `options`, as JSON, all of them optional:
/// `list` (true): with the list of the items; `buttons` (true): without the list there are still those at the right edge, else really only the paper; `playing`: whether the ticker runs, else as the graph says; `names`: "index" or "joined"; `name`: of the file when it is saved
#[wasm_bindgen]
pub async fn start(canvas: HtmlCanvasElement, state: String, options: Option<String>) -> Result<Engine, JsValue> {
    std::panic::set_hook(Box::new(|p| give_up(&p.to_string())));
    let o: Json = options.filter(|o| !o.is_empty()).map_or(Ok(Json::Null), |o| serde_json::from_str(&o)).map_err(|e| error(format!("the options: {e}")))?;
    let state = read(&state)?;
    crate::maths::JOINED.store(o["names"] == "joined", std::sync::atomic::Ordering::Relaxed);
    let scale = window().device_pixel_ratio();
    let (w, h) = size_of(&canvas);
    let from = Instant::now();
    let mut g = Graph::load(&state, ((w as f64 / scale).max(1.0), (h as f64 / scale).max(1.0))).map_err(error)?;
    let (list, buttons) = (o["list"] != false, o["buttons"] != false);
    let mut desk = Desk::new(&state, &mut g, true);
    let loaded = from.elapsed().as_secs_f64() * 1e3;
    if !list {
        desk.shows(&mut g, false, buttons);
    }
    if let Some(on) = o["playing"].as_bool().filter(|&on| on != desk.panel.ui.playing) {
        desk.pause(&mut g);
        debug_assert!(desk.panel.ui.playing == on || g.ticker.is_none());
    }
    let keys: HtmlTextAreaElement = document().create_element("textarea")?.dyn_into()?;
    for (k, v) in [("aria-label", "Graph"), ("autocomplete", "off"), ("autocapitalize", "off"), ("spellcheck", "false"), ("inputmode", "none"),
        ("style", "position:fixed;left:0;top:0;width:1px;height:1px;margin:0;border:0;padding:0;opacity:0;resize:none;overflow:hidden;pointer-events:none")] {
        keys.set_attribute(k, v)?;
    }
    canvas.style().set_property("touch-action", "none")?;
    canvas.after_with_node_1(&keys)?;
    let shared = Rc::new_cyclic(|me| {
        let version = desk.doc.version;
        let page = Page {
            g, stage: Stage::new(desk), sound: None, keys: keys.clone(), began: Instant::now(), buttons, name: o["name"].as_str().unwrap_or("graph").into(), copied: None, cursor: "", visible: true, fingers: vec![], finger: Finger::None, seen: version,
            times: Default::default(), next: Clock::new(me, true, frame), later: Clock::new(me, false, |p| with(p, |p| p.next.set(0))), tells: Clock::new(me, false, told), holds: Clock::new(me, false, |p| with(p, Page::hold)), _listeners: listen(me, &canvas, &keys), size: None, canvas, loaded, film: None,
        };
        Shared { page: RefCell::new(Some(page)), number: COUNT.replace(COUNT.get() + 1), reopens: Cell::new(false), changed: RefCell::default(), failed: RefCell::default() }
    });
    ALL.with_borrow_mut(|all| all.push(Rc::downgrade(&shared)));
    let engine = Engine { shared };
    open(&engine.shared).await?;
    watch(&engine.shared)?;
    let _ = focus(&keys);
    Ok(engine)
}
fn read(state: &str) -> Result<Json, JsValue> {
    let mut state = serde_json::from_str(state).map_err(|e| error(format!("the graph: {e}")))?;
    crate::versions::opened(&mut state);
    Ok(state)
}
fn focus(keys: &HtmlElement) -> Result<(), JsValue> {
    let how = web_sys::FocusOptions::new();
    how.set_prevent_scroll(true);
    keys.focus_with_options(&how)
}
/// of the canvas, in pixels of the screen
fn size_of(canvas: &HtmlCanvasElement) -> (u32, u32) {
    let (r, s) = (canvas.get_bounding_client_rect(), window().device_pixel_ratio());
    ((r.width() * s).round() as u32, (r.height() * s).round() as u32)
}

/// the way to the graphics card, at the beginning and when it was lost
async fn open(shared: &Rc<Shared>) -> Result<(), JsValue> {
    let Some(canvas) = shared.page.borrow().as_ref().map(|p| p.canvas.clone()) else { return Ok(()) };
    let size = size_of(&canvas);
    let instance = wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor::new_without_display_handle()).await;
    let card = async {
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| e.to_string())?;
        let card = Screen::card(&instance, &surface, size).await?;
        Ok::<_, String>((surface, card))
    };
    let (surface, card) = card.await.map_err(|e| error(format!("This browser can't draw the graph: it has neither WebGPU nor WebGL 2. Turn on graphics acceleration in its settings (System) and load the page again. ({e})")))?;
    let mut page = shared.page.borrow_mut();
    // it may have been stopped meanwhile
    let Some(p) = &mut *page else { return Ok(()) };
    let (me, number) = (Rc::downgrade(shared), shared.number);
    card.0.device.set_device_lost_callback(move |why, text| if let Some(p) = all().into_iter().find(|p| p.number == number && why != wgpu::DeviceLostReason::Destroyed) { lost(p, text) });
    let wake = move || if let Some(p) = me.upgrade() { with(&p, |p| p.stage.refresh()) };
    let scale = window().device_pixel_ratio();
    let mut pictures = Pictures::new(Default::default(), Some(Rc::new(wake)));
    pictures.tells = true;
    p.stage.screen = Some(Screen::new(&mut p.g, &mut p.stage.desk, surface, card, pictures, scale));
    p.stage.fit(&mut p.g, size, scale);
    p.stage.refresh();
    p.go_on();
    Ok(())
}
/// the driver began anew, or the card is another one: everything is brought to it again
fn lost(shared: Rc<Shared>, why: String) {
    // a canvas may say it as well as the card
    if shared.reopens.replace(true) {
        return;
    }
    crate::tell(&format!("the graphics card was lost: {why}"));
    if let Ok(mut p) = shared.page.try_borrow_mut() {
        if let Some(p) = p.as_mut() { p.stage.screen = None }
    }
    spawn_local(async move {
        let mut how = Ok(());
        // the browser needs a moment until it has it again
        for ms in [0, 300, 1000, 3000] {
            pause(ms).await;
            how = open(&shared).await;
            if how.is_ok() {
                break;
            }
        }
        shared.reopens.set(false);
        if let Err(e) = how {
            give_up(&text_of(&e));
        }
    });
}
/// Makes programs for the card without stopping the page. `create_render_pipeline` holds up every picture until the driver has read the program, for
/// seconds if it is long; the browser can do that beside them, but wgpu doesn't ask for it. So `work` is done twice: the first time what it asks for is
/// only written down, then the browser makes that, and the second time `work` gets it. False: the card didn't take it.
pub async fn beside<T>(raw: &JsValue, device: &wgpu::Device, work: impl Fn() -> T) -> (T, bool) {
    use js_sys::{Array, Function, Promise, Reflect};
    // for as long as `work` runs, this is asked instead of the browser
    let instead = |f: Box<dyn FnMut(JsValue) -> JsValue>| {
        let (name, f) = (JsValue::from("createRenderPipeline"), Closure::wrap(f));
        let _ = Reflect::set(raw, &name, f.as_ref());
        let made = work();
        let _ = Reflect::delete_property(raw.unchecked_ref::<js_sys::Object>(), &name);
        made
    };
    // (a text that isn't taken is told by its programs, and once more here)
    let scopes = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal].map(|k| device.push_error_scope(k));
    let (asked, own) = { let a = Array::new(); (a.clone(), a) };
    let first = instead(Box::new(move |how| { own.push(&how); js_sys::Object::new().into() }));
    let [outer, inner] = scopes;
    let (inner, outer) = (inner.pop(), outer.pop());
    let make = Reflect::get(raw, &"createRenderPipelineAsync".into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
    let Some(make) = make else { return (first, false) };
    // everything is asked for before anything is waited for: each answer comes from another process
    let all: Array = asked.iter().map(|how| make.call1(raw, &how).unwrap_or_else(|e| Promise::reject(&e).into())).collect();
    let Ok(ready) = JsFuture::from(Promise::all(&all)).await else { return (first, false) };
    if inner.await.or(outer.await).is_some() {
        return (first, false);
    }
    let ready: Array = ready.unchecked_into();
    (instead(Box::new(move |_| ready.shift())), true)
}
/// so many milliseconds
pub async fn pause(ms: i32) {
    let _ = JsFuture::from(js_sys::Promise::new(&mut |done, _| { let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms); })).await;
}
fn text_of(e: &JsValue) -> String {
    e.dyn_ref::<js_sys::Error>().map_or_else(|| format!("{e:?}"), |e| e.message().into())
}

/// Something to do with the page, if it is still there; afterwards its next picture is asked for, and what it wants of the browser is done.
fn with(shared: &Rc<Shared>, f: impl FnOnce(&mut Page)) {
    let wants = {
        let Ok(mut page) = shared.page.try_borrow_mut() else { return broken(shared) };
        let Some(p) = &mut *page else { return };
        f(p);
        let wants = std::mem::take(&mut p.stage.desk.wants);
        p.go_on();
        wants
    };
    for w in wants {
        do_wanted(shared, w);
    }
}
/// Something is at work with the page. If it still is when the browser has nothing else to do, the browser broke it off, as when its stack was full: it can't go on.
fn broken(shared: &Rc<Shared>) {
    let shared = shared.clone();
    spawn_local(async move {
        if shared.page.try_borrow_mut().is_err() && shared.failed.borrow().is_some() {
            give_up("the browser broke it off in the middle of its work");
        }
    });
}
fn frame(shared: &Rc<Shared>) {
    with(shared, |p| {
        p.next.id = None;
        p.frame();
    });
}
/// the graph was changed, and nothing since for a while
fn told(shared: &Rc<Shared>) {
    let f = shared.changed.borrow().clone();
    if let Some(f) = f {
        let _ = f.call0(&JsValue::NULL);
    }
}

fn do_wanted(shared: &Rc<Shared>, want: Want) {
    match want {
        // the page is the one who closes it
        Want::Close => {}
        Want::Copy(text) => {
            let Some(keys) = shared.page.borrow_mut().as_mut().map(|p| { p.copied = Some(text); p.keys.clone() }) else { return };
            // a copy event comes from this, if something is chosen
            keys.set_value(" ");
            keys.select();
            let _ = document().unchecked_into::<web_sys::HtmlDocument>().exec_command("copy");
            keys.set_value("");
        }
        Want::Link(url) => {
            if url.starts_with("https://") || url.starts_with("http://") {
                let _ = window().open_with_url_and_target_and_features(&url, "_blank", "noopener");
            }
        }
        Want::Save(_) => {
            let Some((name, text)) = shared.page.borrow_mut().as_mut().map(|p| (format!("{}.json", p.name), p.state())) else { return };
            let how = download(&name, &text).map(|_| name).map_err(|e| text_of(&e));
            with(shared, |p| p.stage.desk.saved(how));
        }
        Want::Open => choose_file(shared, ".json,application/json", |shared, file| async move {
            let text = JsFuture::from(file.text()).await.map_err(|e| text_of(&e))?.as_string().unwrap_or_default();
            let state = read(&text).map_err(|e| format!("{}: {}", file.name(), text_of(&e)))?;
            let mut how = Ok(());
            with(&shared, |p| {
                how = p.stage.desk.open(&mut p.g, &state);
                (p.name, p.seen) = (stem(&file), u64::MAX);
            });
            how.map_err(|e| format!("{}: {e}", file.name()))
        }),
        Want::New => with(shared, |p| {
            let _ = p.stage.desk.open(&mut p.g, &crate::doc::Doc::blank());
            (p.name, p.seen) = ("graph".into(), u64::MAX);
        }),
        Want::Picture(id) => choose_file(shared, "image/png,image/jpeg,image/gif,image/webp", move |shared, file| picture(shared, id, file)),
    }
}
/// a file's name without its kind
fn stem(file: &File) -> String {
    let name = file.name();
    name.rsplit_once('.').map_or(name.as_str(), |n| n.0).to_string()
}
async fn picture(shared: Rc<Shared>, id: Id, file: File) -> Result<(), String> {
    let (url, size) = crate::pictures::written(&file).await?;
    with(&shared, |p| p.stage.desk.picture(&mut p.g, &id, &stem(&file), url, size));
    Ok(())
}
fn download(name: &str, text: &str) -> Result<(), JsValue> {
    let how = web_sys::BlobPropertyBag::new();
    how.set_type("application/json");
    let url = web_sys::Url::create_object_url_with_blob(&web_sys::Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&text.into()), &how)?)?;
    let a: web_sys::HtmlAnchorElement = document().create_element("a")?.dyn_into()?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    // when the browser has read it
    let gone = Closure::once_into_js(move || web_sys::Url::revoke_object_url(&url));
    window().set_timeout_with_callback_and_timeout_and_arguments_0(gone.unchecked_ref(), 60_000)?;
    Ok(())
}
/// the browser's window for files; what goes wrong is said at the foot of the graph
fn choose_file<F: Future<Output = Result<(), String>> + 'static>(shared: &Rc<Shared>, kinds: &str, then: impl FnOnce(Rc<Shared>, File) -> F + 'static) {
    let Ok(Ok(input)) = document().create_element("input").map(|e| e.dyn_into::<HtmlInputElement>()) else { return };
    input.set_type("file");
    input.set_accept(kinds);
    let (shared, from) = (shared.clone(), input.clone());
    let chosen = Closure::once_into_js(move || {
        if let Some(file) = from.files().and_then(|f| f.get(0)) {
            spawn_local(try_file(shared.clone(), then(shared, file)));
        }
    });
    input.set_onchange(Some(chosen.unchecked_ref()));
    input.click();
}
async fn try_file(shared: Rc<Shared>, how: impl Future<Output = Result<(), String>>) {
    if let Err(e) = how.await {
        with(&shared, |p| p.stage.desk.saved(Err(e)));
    }
}

// ---------------------------------------------------------------- events

fn listener<E: FromWasmAbi + JsCast + 'static>(page: &Weak<Shared>, to: &EventTarget, name: &'static str, does: fn(&Rc<Shared>, E)) -> Listener {
    let page = page.clone();
    let done = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| if let Some(p) = page.upgrade() { does(&p, e.unchecked_into()) });
    let how = web_sys::AddEventListenerOptions::new();
    // else the browser scrolls first and asks later
    how.set_passive(false);
    let _ = to.add_event_listener_with_callback_and_add_event_listener_options(name, done.as_ref().unchecked_ref(), &how);
    Listener { to: to.clone(), name, done }
}
fn listen(me: &Weak<Shared>, canvas: &HtmlCanvasElement, keys: &HtmlTextAreaElement) -> Vec<Listener> {
    vec![
        listener(me, canvas, "pointerdown", |p, e: PointerEvent| with(p, |p| p.down(&e))),
        listener(me, canvas, "pointermove", |p, e: PointerEvent| with(p, |p| p.moved(&e))),
        listener(me, canvas, "pointerup", |p, e: PointerEvent| with(p, |p| p.up(&e))),
        listener(me, canvas, "pointercancel", |p, e: PointerEvent| with(p, |p| p.up(&e))),
        // else the canvas would take the keys
        listener(me, canvas, "mousedown", |_, e: Event| e.prevent_default()),
        listener(me, canvas, "wheel", |p, e: WheelEvent| with(p, |p| p.wheel(&e))),
        listener(me, canvas, "dragover", |_, e: Event| e.prevent_default()),
        listener(me, canvas, "drop", |p, e: DragEvent| {
            e.prevent_default();
            if let Some(file) = e.data_transfer().and_then(|d| d.files()).and_then(|f| f.get(0)) {
                spawn_local(try_file(p.clone(), picture(p.clone(), "".into(), file)));
            }
        }),
        listener(me, canvas, "webglcontextlost", |p, e: Event| {
            e.prevent_default();
            with(p, |p| p.stage.screen = None);
        }),
        listener(me, canvas, "webglcontextrestored", |p, _: Event| lost(p.clone(), "WebGL".into())),
        listener(me, keys, "keydown", |p, e: KeyboardEvent| with(p, |p| p.key(&e))),
        listener(me, keys, "keyup", |p, e: KeyboardEvent| with(p, |p| p.stage.desk.shift(&mut p.g, e.shift_key()))),
        listener(me, keys, "blur", |p, _: Event| with(p, |p| p.stage.desk.shift(&mut p.g, false))),
        // what an input method or the keyboard of a phone wrote
        listener(me, keys, "input", |p, e: InputEvent| if !e.is_composing() { with(p, Page::written) }),
        listener(me, keys, "compositionend", |p, _: Event| with(p, Page::written)),
        listener(me, keys, "copy", |p, e: ClipboardEvent| with(p, |p| p.copy(&e, "c"))),
        listener(me, keys, "cut", |p, e: ClipboardEvent| with(p, |p| p.copy(&e, "x"))),
        listener(me, keys, "paste", |p, e: ClipboardEvent| {
            e.prevent_default();
            let text = e.clipboard_data().and_then(|d| d.get_data("text/plain").ok()).unwrap_or_default();
            with(p, |p| if !p.stage.desk.panel.gone || p.stage.desk.typing() { p.stage.desk.paste(&mut p.g, &text) });
        }),
    ]
}
/// the canvas is told to have another size, or the screen another number of pixels
fn watch(shared: &Rc<Shared>) -> Result<(), JsValue> {
    let me = Rc::downgrade(shared);
    let done = Closure::<dyn FnMut(js_sys::Array)>::new(move |all: js_sys::Array| {
        let Some(shared) = me.upgrade() else { return };
        // exactly as many pixels as the browser gives it, where it says so (and doesn't only play another screen)
        let e = all.get(all.length().saturating_sub(1));
        let exact = js_sys::Reflect::get(&e, &"devicePixelContentBoxSize".into()).ok().and_then(|b| b.dyn_into::<js_sys::Array>().ok()).map(|b| b.get(0).unchecked_into::<web_sys::ResizeObserverSize>());
        with(&shared, |p| {
            let near = size_of(&p.canvas);
            let size = exact.map(|s| (s.inline_size() as u32, s.block_size() as u32)).filter(|s| s.0.abs_diff(near.0) < 3 && s.1.abs_diff(near.1) < 3).unwrap_or(near);
            p.visible = size.0 > 0 && size.1 > 0;
            // a film keeps its own size; afterwards this one is asked for
            if p.film.is_some() {
                return;
            }
            if !p.visible {
                p.next.clear();
                p.later.clear();
                return;
            }
            p.stage.fit(&mut p.g, size, window().device_pixel_ratio());
            // a canvas is empty when its size was set: no waiting for the next picture
            p.draw();
        });
    });
    let o = web_sys::ResizeObserver::new(done.as_ref().unchecked_ref())?;
    let mut page = shared.page.borrow_mut();
    let Some(p) = &mut *page else { return Ok(()) };
    let how = web_sys::ResizeObserverOptions::new();
    how.set_box(web_sys::ResizeObserverBoxOptions::DevicePixelContentBox);
    o.observe_with_options(&p.canvas, &how);
    p.size = Some((o, done));
    Ok(())
}

impl Page {
    // ---------------------------------------------------------------- time

    /// so many milliseconds until there is something to do: the browser calls then
    fn go_on(&mut self) {
        // a film goes on when the page says so
        if self.film.is_some() {
            return;
        }
        let version = self.stage.desk.doc.version;
        if version != self.seen {
            self.seen = version;
            self.tells.set(TOLD);
        }
        if self.next.id.is_some() || self.stage.screen.is_none() || !self.visible {
            return;
        }
        let ms = self.stage.rest(&mut self.g);
        self.later.clear();
        if ms < SOON {
            self.next.set(0);
        } else if ms.is_finite() {
            self.later.set((ms - SOON / 2.0).min(1e9) as i32);
        }
    }
    fn frame(&mut self) {
        self.stage.desk.at(&mut self.g, self.began.elapsed().as_secs_f64() * 1e3);
        if let Some((done, ms)) = self.stage.tick(&mut self.g) {
            self.note(1, ms);
            self.stage.say(done.error);
        }
        self.draw();
    }
    fn draw(&mut self) {
        if let Some(took) = self.stage.draw(&mut self.g, false, || {}) {
            self.note(0, took.made);
        }
        self.sing();
    }
    fn sing(&mut self) {
        let on = self.stage.desk.panel.ui.tones && !self.stage.desk.panel.ui.muted;
        if !on && self.sound.is_none() {
            return;
        }
        let now = if on { crate::sound::heard(&mut self.g).into_iter().map(|(i, v)| (self.g.items[i].id.clone(), v)).collect() } else { vec![] };
        let how = (|| {
            if self.sound.is_none() {
                self.sound = Some(crate::sound::Sound::new()?);
            }
            self.sound.as_mut().unwrap().play(now)
        })();
        if let Err(e) = how {
            self.stage.say(Some(format!("no sound: {}", text_of(&e)).into()));
            self.stage.desk.panel.ui.muted = true;
        }
    }
    fn note(&mut self, what: usize, ms: f64) {
        let t = &mut self.times[what];
        t.truncate(KEPT - 1);
        t.push_front(ms);
    }
    fn state(&mut self) -> String {
        // while a film is made: of the graph, not of the film
        let mut state = match &mut self.film { Some((f, _)) => f.desk.state(&f.g), None => self.stage.desk.state(&self.g) };
        crate::versions::saved(&mut state);
        state.to_string()
    }

    // ---------------------------------------------------------------- a film

    /// what is shown gives way to a graph like it, on a canvas of another size
    fn begin(&mut self, how: &Json) -> Result<(), String> {
        self.end();
        let Some(s) = &self.stage.screen else { return Err("The graphics card isn't ready.".into()) };
        let side = |k: &str| how[k].as_u64().and_then(|v| u32::try_from(v).ok()).unwrap_or(0);
        let (size, most) = ((side("width"), side("height")), s.gpu.device.limits().max_texture_dimension_2d);
        if size.0 > most || size.1 > most {
            return Err(format!("This graphics card draws pictures of up to {most} x {most} pixels."));
        }
        let range = how["range"].as_array().filter(|r| r.len() == 4).map(|r| [0, 1, 2, 3].map(|k| r[k].as_f64().unwrap_or(f64::NAN)));
        let state = self.stage.desk.state(&self.g);
        let mut film = Film::new(&state, &self.g, size, how["scale"].as_f64().unwrap_or(1.0), range)?;
        // what can't be had isn't asked for again
        film.desk.panel.ui.failed.clone_from(&self.stage.desk.panel.ui.failed);
        for c in [&mut self.next, &mut self.later, &mut self.holds] {
            c.clear();
        }
        self.stage.desk.drop_held(&mut self.g);
        self.fingers.clear();
        self.finger = Finger::None;
        self.change(&mut film);
        self.stage.fit(&mut self.g, size, self.stage.desk.scale);
        self.film = Some((film, Instant::now()));
        for e in [self.canvas.unchecked_ref::<web_sys::Element>(), self.keys.unchecked_ref()] {
            let _ = e.set_attribute("inert", "");
        }
        Ok(())
    }
    fn change(&mut self, film: &mut Film) {
        std::mem::swap(&mut self.g, &mut film.g);
        self.stage.change(&mut film.desk);
    }
    /// one step, and its picture is on the canvas until the page gives way to the browser
    fn film(&mut self, how: &Json) -> Result<Option<String>, String> {
        let Some((film, _)) = &mut self.film else { return Err("The film was ended.".into()) };
        let said = film::step(&mut self.g, &mut self.stage.desk, &mut film.time, how)?;
        for _ in 0..2 {
            self.stage.refresh();
            if self.stage.draw(&mut self.g, false, || {}).is_some_and(|t| t.drawn.is_some()) {
                return Ok(said);
            }
        }
        Err("The graphics card was lost.".into())
    }
    /// everything as it was before the film; no time has passed for it
    fn end(&mut self) {
        let Some((mut film, since)) = self.film.take() else { return };
        self.change(&mut film);
        self.began += since.elapsed();
        for e in [self.canvas.unchecked_ref::<web_sys::Element>(), self.keys.unchecked_ref()] {
            let _ = e.remove_attribute("inert");
        }
        self.stage.fit(&mut self.g, size_of(&self.canvas), window().device_pixel_ratio());
        if self.visible {
            self.draw();
        }
    }

    // ---------------------------------------------------------------- the mouse, and fingers

    /// where an event was, in pixels of the canvas
    fn place(&self, e: &PointerEvent) -> (f64, f64) {
        let k = self.canvas.width() as f64 / (self.canvas.client_width() as f64).max(1.0);
        (e.offset_x() as f64 * k, e.offset_y() as f64 * k)
    }
    fn go_to(&mut self, x: f64, y: f64) {
        let cursor = match self.stage.desk.move_to(&mut self.g, x, y) {
            Cursor::Plain => "default",
            Cursor::Hand => "pointer",
            Cursor::Grab => "grab",
            Cursor::Grabbing => "grabbing",
            Cursor::Text => "text",
            Cursor::Edge => "ew-resize",
            Cursor::Move => "move",
            Cursor::Up => "ns-resize",
            Cursor::Both => "nesw-resize",
        };
        if self.cursor != cursor {
            self.cursor = cursor;
            let _ = self.canvas.style().set_property("cursor", cursor);
        }
    }
    fn clicked(&mut self, done: Option<Done>) {
        self.stage.desk.clicks.clear();
        self.stage.say(done.and_then(|d| d.error));
    }
    fn press(&mut self) {
        self.stage.desk.press(&mut self.g);
        self.say_keyboard();
    }
    fn release(&mut self) {
        let done = self.stage.desk.release(&mut self.g);
        self.clicked(done);
        self.say_keyboard();
    }
    /// a phone shows its keyboard for words only: formulas have the one of the list
    fn say_keyboard(&self) {
        let words = matches!(&self.stage.desk.panel.ui.focus, Some(Focus { edit: Edit::Plain(_), .. }));
        let _ = self.keys.set_attribute("inputmode", if words { "text" } else { "none" });
    }

    fn down(&mut self, e: &PointerEvent) {
        let touch = e.pointer_type() == "touch";
        if e.button() != 0 {
            return;
        }
        let _ = self.canvas.set_pointer_capture(e.pointer_id());
        // the window of an input method opens beside this
        for (k, v) in [("left", e.client_x()), ("top", e.client_y())] {
            let _ = self.keys.style().set_property(k, &format!("{v}px"));
        }
        let _ = focus(&self.keys);
        let (x, y) = self.place(e);
        self.stage.desk.finger(touch);
        self.stage.desk.shift(&mut self.g, e.shift_key());
        if !touch {
            self.go_to(x, y);
            return self.press();
        }
        self.fingers.push((e.pointer_id(), x, y));
        match self.fingers.len() {
            1 => {
                self.go_to(x, y);
                self.finger = if self.stage.desk.on_list() { Finger::Waits(x, y) } else { Finger::Mouse };
                match self.finger { Finger::Mouse => self.press(), _ => self.holds.set(HOLDS) }
            }
            _ => {
                self.holds.clear();
                if self.finger == Finger::Mouse {
                    self.stage.desk.drop_held(&mut self.g);
                }
                self.finger = Finger::Over;
            }
        }
    }
    /// a finger rests: it has hold of what is under it, as a button that is held down
    fn hold(&mut self) {
        if let Finger::Waits(..) = self.finger {
            self.finger = Finger::Mouse;
            self.press();
        }
    }
    fn moved(&mut self, e: &PointerEvent) {
        let (x, y) = self.place(e);
        self.stage.desk.shift(&mut self.g, e.shift_key());
        if e.pointer_type() != "touch" {
            return self.go_to(x, y);
        }
        let Some(k) = self.fingers.iter().position(|f| f.0 == e.pointer_id()) else { return };
        let two = |f: &[(i32, f64, f64)]| f.get(1).map(|b| (((f[0].1 + b.1) / 2.0, (f[0].2 + b.2) / 2.0), (f[0].1 - b.1).hypot(f[0].2 - b.2).max(1.0)));
        let before = two(&self.fingers);
        (self.fingers[k].1, self.fingers[k].2) = (x, y);
        if let (Some((from, near)), Some((to, far))) = (before, two(&self.fingers)) {
            return self.stage.desk.pinch(&mut self.g, from, to, far / near);
        }
        match self.finger {
            Finger::Mouse => self.go_to(x, y),
            Finger::Rolls(last) => {
                self.stage.desk.panel.scroll((last - y) as f32);
                self.stage.desk.again = true;
                self.finger = Finger::Rolls(y);
            }
            Finger::Waits(x0, y0) if (x - x0).hypot(y - y0) > TAP * self.stage.desk.scale => {
                self.holds.clear();
                if (y - y0).abs() > (x - x0).abs() {
                    self.finger = Finger::Rolls(y);
                } else {
                    self.finger = Finger::Mouse;
                    self.press();
                    self.go_to(x, y);
                }
            }
            _ => {}
        }
    }
    fn up(&mut self, e: &PointerEvent) {
        let gone = e.type_() == "pointercancel";
        let (x, y) = self.place(e);
        if e.pointer_type() != "touch" {
            if e.button() == 0 || gone {
                if gone { self.stage.desk.drop_held(&mut self.g) } else { self.go_to(x, y); self.release() }
            }
            return;
        }
        self.fingers.retain(|f| f.0 != e.pointer_id());
        self.holds.clear();
        if !self.fingers.is_empty() {
            return;
        }
        match std::mem::replace(&mut self.finger, Finger::None) {
            Finger::Mouse if gone => self.stage.desk.drop_held(&mut self.g),
            Finger::Mouse => self.release(),
            Finger::Waits(..) if !gone => {
                self.press();
                self.release();
            }
            _ => {}
        }
        // no finger rests above the glass
        self.go_to(-1.0, -1.0);
    }
    fn wheel(&mut self, e: &WheelEvent) {
        e.prevent_default();
        let (x, y) = self.place(e.unchecked_ref());
        self.go_to(x, y);
        let one = match e.delta_mode() { WheelEvent::DOM_DELTA_LINE => 3.0, WheelEvent::DOM_DELTA_PAGE => 1.0, _ => 100.0 };
        // (to the side there is nothing to move)
        if e.delta_y() != 0.0 {
            self.stage.desk.wheel(&mut self.g, -e.delta_y() / one);
        }
    }

    // ---------------------------------------------------------------- the keys

    fn key(&mut self, e: &KeyboardEvent) {
        self.stage.desk.shift(&mut self.g, e.shift_key());
        let (name, ctrl, alt) = (e.key(), e.ctrl_key() || e.meta_key(), e.alt_key());
        // the right Alt key writes signs: Windows says Ctrl and Alt then
        let sign = ctrl && alt && name.chars().count() == 1 && name.chars().all(|c| !c.is_ascii_alphanumeric() && !matches!(c, '=' | '+' | '-'));
        let m = Mods { shift: e.shift_key(), ctrl: ctrl && !sign, alt: alt && !sign };
        let desk = &mut self.stage.desk;
        let key = match name.as_str() {
            "Backspace" => Key::Back,
            "Delete" => Key::Delete,
            "ArrowLeft" => Key::Left,
            "ArrowRight" => Key::Right,
            "ArrowUp" => Key::Up,
            "ArrowDown" => Key::Down,
            "Home" => Key::Home,
            "End" => Key::End,
            "Tab" => Key::Tab,
            "Enter" => Key::Enter,
            "Escape" if !e.repeat() => Key::Escape,
            " " if e.repeat() && !desk.typing() => return e.prevent_default(),
            "PageUp" | "PageDown" if !m.ctrl && !m.alt => {
                e.prevent_default();
                return desk.page(&mut self.g, name == "PageUp");
            }
            // letters under Ctrl and Alt, whatever the keyboard writes with them
            _ if m.ctrl && m.alt => match e.code().as_str() {
                c if c.starts_with("Key") => Key::Text(c[3..].to_lowercase()),
                "Equal" | "NumpadAdd" => Key::Text("=".into()),
                "Minus" | "NumpadSubtract" => Key::Text("-".into()),
                "Digit0" | "Numpad0" => Key::Text("0".into()),
                _ => return,
            },
            // an input method is at work, or it is no sign at all: F5, "Dead"
            c if e.is_composing() || c.chars().count() != 1 => return,
            c => Key::Text(c.into()),
        };
        // (copying and pasting have events of their own)
        if desk.takes(&key, m) {
            e.prevent_default();
            desk.key(&mut self.g, key, m);
            self.say_keyboard();
        }
    }
    fn written(&mut self) {
        let text = self.keys.value();
        self.keys.set_value("");
        for c in text.chars() {
            self.stage.desk.key(&mut self.g, if c == '\n' { Key::Enter } else { Key::Text(c.into()) }, Mods::default());
        }
    }
    /// what a button of the list copied, or what is chosen where something is typed
    fn copy(&mut self, e: &ClipboardEvent, key: &str) {
        let text = self.copied.take().or_else(|| {
            self.stage.desk.key(&mut self.g, Key::Text(key.into()), Mods { ctrl: true, ..Mods::default() });
            let wants = &mut self.stage.desk.wants;
            let i = wants.iter().position(|w| matches!(w, Want::Copy(_)))?;
            match wants.remove(i) { Want::Copy(t) => Some(t), _ => None }
        });
        if let (Some(t), Some(d)) = (text, e.clipboard_data()) {
            e.prevent_default();
            let _ = d.set_data("text/plain", &t);
        }
    }
}

// ---------------------------------------------------------------- what the page calls

#[wasm_bindgen]
impl Engine {
    fn page<T>(&self, f: impl FnOnce(&mut Page) -> Result<T, String>) -> Result<T, JsValue> {
        let mut out = Err("the engine was stopped".into());
        with(&self.shared, |p| out = f(p));
        out.map_err(error)
    }
    /// the same for what changes the graph: a film that is being made ends before
    fn changing<T>(&self, f: impl FnOnce(&mut Page) -> Result<T, String>) -> Result<T, JsValue> {
        self.page(|p| {
            p.end();
            f(p)
        })
    }
    /// the graph as it is now, as JSON for `Calc.setState`: with what was typed, dragged and clicked and what the ticker did
    pub fn state(&self) -> Result<String, JsValue> {
        self.page(|p| Ok(p.state()))
    }
    /// another graph
    pub fn load(&self, state: &str) -> Result<(), JsValue> {
        let state = read(state)?;
        self.changing(|p| {
            let from = Instant::now();
            p.stage.desk.open(&mut p.g, &state)?;
            p.loaded = from.elapsed().as_secs_f64() * 1e3;
            p.seen = p.stage.desk.doc.version;
            Ok(())
        })
    }
    /// These items (a JSON list) take the places of those with the same ids, new ones come behind the last; everything else keeps the value it has now
    pub fn update(&self, items: &str) -> Result<(), JsValue> {
        let mut state = json!({ "expressions": { "list": serde_json::from_str::<Vec<Json>>(items).map_err(|e| error(format!("the items: {e}")))? } });
        crate::versions::opened(&mut state);
        let Json::Array(items) = state["expressions"]["list"].take() else { return Ok(()) };
        self.changing(|p| {
            p.stage.desk.replace(&mut p.g, items);
            p.seen = p.stage.desk.doc.version;
            Ok(())
        })
    }
    /// called without anything when the graph was changed by hand (typed, dragged, clicked, moved, undone) and that has rested for a moment; not for the ticker, `load` and `update`
    pub fn on_change(&self, callback: Option<js_sys::Function>) {
        *self.shared.changed.borrow_mut() = callback;
    }
    /// called once with the reason if the engine can't go on; it is stopped then
    pub fn on_error(&self, callback: Option<js_sys::Function>) {
        *self.shared.failed.borrow_mut() = callback;
    }
    /// the ticker runs or rests
    pub fn set_playing(&self, on: bool) -> Result<(), JsValue> {
        self.changing(|p| {
            if p.stage.desk.panel.ui.playing != on { p.stage.desk.pause(&mut p.g) }
            Ok(())
        })
    }
    /// with the list of the items, or without: what stays then is what the option `buttons` says
    pub fn show_list(&self, yes: bool) -> Result<(), JsValue> {
        self.changing(|p| {
            if p.stage.desk.panel.gone == yes { p.stage.desk.shows(&mut p.g, yes, p.buttons) }
            Ok(())
        })
    }
    /// the keys go to the engine from now on, as after a click on it
    pub fn focus(&self) -> Result<(), JsValue> {
        let keys = self.page(|p| Ok(p.keys.clone()))?;
        focus(&keys)
    }
    /// Milliseconds of the processor for the last pictures and ticks, median and worst: { frame, frameWorst, tick, tickWorst, pictures, playing, drawnWith }
    pub fn stats(&self) -> Result<JsValue, JsValue> {
        let all = self.page(|p| {
            let [frame, tick] = [0, 1].map(|k| { let mut t: Vec<f64> = p.times[k].iter().copied().collect(); t.sort_by(f64::total_cmp); [t.get(t.len() / 2).copied().unwrap_or(0.0), t.last().copied().unwrap_or(0.0)] });
            let s = p.stage.screen.as_ref();
            Ok(json!({ "frame": frame[0], "frameWorst": frame[1], "tick": tick[0], "tickWorst": tick[1], "pictures": s.map(|s| s.pictures().len()), "playing": p.stage.desk.panel.ui.playing && p.g.ticker.is_some(), "drawnWith": s.map(|s| s.gpu.name.clone()) }).to_string())
        })?;
        js_sys::JSON::parse(&all)
    }
    /// The costs of the running graph are kept from now on, or no longer: `numbers`
    pub fn measure(&self, on: bool) -> Result<(), JsValue> {
        self.page(|p| {
            if on != p.stage.numbers.is_some() {
                let g = match &mut p.film { Some((f, _)) => &mut f.g, None => &mut p.g };
                p.stage.numbers = on.then(|| Box::new(crate::numbers::Numbers::new(g)));
                if !on { crate::numbers::off(g) }
            }
            Ok(())
        })
    }
    /// What the last five seconds cost, as JSON; null without `measure`, or while a film is made. docs/engine.md says what is in it
    pub fn numbers(&self) -> Result<String, JsValue> {
        self.page(|p| {
            let (Some(n), Some(s), None) = (&mut p.stage.numbers, &p.stage.screen, &p.film) else { return Ok("null".into()) };
            Ok(n.tell(&mut p.g, &p.stage.sheet, s.pictures(), p.loaded).to_string())
        })
    }

    /// What a film can be made of, as JSON: { ticker, plays, own, sliders, actions, range, size, most, waits }. `own`: pictures a second at which it runs by itself;
    /// `size`: of the graph in pixels of the page; `most`: pixels a side can have; `waits`: pictures of the graph haven't come yet
    pub fn film_things(&self) -> Result<String, JsValue> {
        self.page(|p| {
            let mut t = match &mut p.film { Some((f, _)) => film::things(&mut f.g, &f.desk), None => film::things(&mut p.g, &p.stage.desk) };
            t["most"] = p.stage.screen.as_ref().map(|s| s.gpu.device.limits().max_texture_dimension_2d).into();
            t["waits"] = p.stage.screen.as_ref().is_some_and(|s| s.waits()).into();
            Ok(t.to_string())
        })
    }
    /// From here to `film_end` the canvas shows only what `film_step` draws. `how`, as JSON: { width, height, scale: pixels of the film for one of the graph,
    /// range: [left, right, bottom, top] or null for what is seen now }. The graph itself rests, and is what `state` gives
    pub fn film_begin(&self, how: &str) -> Result<(), JsValue> {
        let how: Json = serde_json::from_str(how).map_err(|e| error(format!("the film: {e}")))?;
        self.page(|p| p.begin(&how))
    }
    /// One step (film.rs: `step`) and the picture after it, which can be read from the canvas until the page gives way to the browser. Gives back what is wrong with an action
    pub fn film_step(&self, how: &str) -> Result<Option<String>, JsValue> {
        let how: Json = serde_json::from_str(how).map_err(|e| error(format!("the step: {e}")))?;
        self.page(|p| p.film(&how))
    }
    /// everything as it was before the film
    pub fn film_end(&self) -> Result<(), JsValue> {
        self.page(|p| { p.end(); Ok(()) })
    }
    /// what of the graph this engine doesn't have, one line for each
    pub fn missing(&self) -> Result<Vec<String>, JsValue> {
        self.page(|p| {
            let kinds = p.g.items.iter().filter_map(|i| match i.kind { crate::graph::Kind::NotYet(what) => Some(format!("item {} is {what}", i.id)), _ => None });
            Ok(kinds.chain(p.g.unknown()).collect())
        })
    }
    /// a formula worked out with the values of now, as JSON: {"type": 1, "value": 5}, `type` as in print.rs
    pub fn value(&self, latex: &str) -> Result<String, JsValue> {
        self.page(|p| {
            // of the graph, not of a film that is being made
            let g = match &mut p.film { Some((f, _)) => &mut f.g, None => &mut p.g };
            let (v, ty) = g.eval(latex)?;
            Ok(json!({ "type": crate::print::code_of(ty), "value": crate::print::to_json(&v) }).to_string())
        })
    }
    /// steps of a script (docs/engine.md), all of them at once: for tests
    pub fn step(&self, steps: &str) -> Result<(), JsValue> {
        let steps: Vec<Json> = serde_json::from_str(steps).map_err(|e| error(format!("the steps: {e}")))?;
        self.changing(|p| {
            for s in steps {
                if p.stage.desk.step(&mut p.g, &s)?.is_none() {
                    crate::play::play(&mut p.g, &Json::from(vec![s]), false, None, None)?;
                }
            }
            p.stage.desk.again = true;
            Ok(())
        })
    }
    /// everything ends and is given back; the canvas can be used again
    pub fn stop(&self) {
        let page = self.shared.page.try_borrow_mut().ok().and_then(|mut p| p.take());
        drop(page);
        self.on_change(None);
        self.on_error(None);
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}
