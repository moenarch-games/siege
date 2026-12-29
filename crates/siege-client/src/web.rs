//! The page around the canvas (`web/index.html`).

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        show_error(&info.to_string());
    }));
    super::run();
}

/// A parameter of the page's address.
pub fn query(name: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get(name)
}

fn body() -> Option<web_sys::HtmlElement> {
    web_sys::window()?.document()?.body()
}

/// Puts the seed of a castle (`seed`) or of a march (`campaign`) and the difficulty into the page's
/// address, so the link leads to it.
pub fn remember(what: &str, (seed, difficulty): (u32, siege_sim::Difficulty)) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let search = window.location().search().unwrap_or_default();
    let (Ok(parameters), Ok(history)) = (
        web_sys::UrlSearchParams::new_with_str(&search),
        window.history(),
    ) else {
        return;
    };
    parameters.delete("seed");
    parameters.delete("campaign");
    parameters.set(what, &seed.to_string());
    parameters.set("difficulty", &difficulty.name().to_lowercase());
    let address = format!("?{}", String::from(parameters.to_string()));
    let null = wasm_bindgen::JsValue::NULL;
    let _ = history.replace_state_with_url(&null, "", Some(&address));
}

/// Asks for a castle's seed with the browser's prompt.
pub fn ask_seed(now: u32) -> Option<u32> {
    let window = web_sys::window()?;
    let answer = window
        .prompt_with_message_and_default("The castle's seed (a number):", &now.to_string())
        .ok()??;
    answer.trim().parse().ok()
}

/// The first frame is on its way: the page takes its loading note away.
pub fn ready() {
    if let Some(body) = body() {
        let _ = body.set_attribute("data-ready", "");
    }
}

/// Shows `message` instead of the game.
pub fn show_error(message: &str) {
    let note = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("note"));
    if let (Some(body), Some(note)) = (body(), note) {
        let _ = body.set_attribute("data-failed", "");
        note.set_text_content(Some(&format!("Siege could not run: {message}")));
    }
}

/// Puts the siege's state on the page (`window.siege`, JSON) for its checks.
pub fn publish(state: &str) {
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(&window, &"siege".into(), &state.into());
    }
}

/// Asks for a file beside the page. What is asked for at once comes at once.
pub fn ask(path: &str) -> Result<js_sys::Promise, String> {
    let window = web_sys::window().ok_or("no window")?;
    Ok(window.fetch_with_str(path))
}

/// The bytes of a gzipped file that was asked for.
pub async fn unpacked(asked: Result<js_sys::Promise, String>) -> Result<Vec<u8>, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let error = |error: wasm_bindgen::JsValue| format!("{error:?}");
    let response: web_sys::Response = JsFuture::from(asked?)
        .await
        .map_err(error)?
        .unchecked_into();
    if !response.ok() {
        return Err(format!("{}: {}", response.url(), response.status()));
    }
    // web-sys has no `DecompressionStream` yet but behind a flag.
    let of = |what: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(what, &name.into());
    let class = of(&js_sys::global(), "DecompressionStream").map_err(error)?;
    let class = class.dyn_into::<js_sys::Function>();
    let class = class.map_err(|_| "this browser cannot unpack the kits")?;
    let gunzip = js_sys::Reflect::construct(&class, &js_sys::Array::of1(&"gzip".into()));
    let gunzip = gunzip.map_err(error)?;
    let ends = web_sys::ReadableWritablePair::new(
        of(&gunzip, "readable").map_err(error)?.unchecked_ref(),
        of(&gunzip, "writable").map_err(error)?.unchecked_ref(),
    );
    let packed = response.body().ok_or("an empty answer")?;
    let stream = packed.pipe_through(&ends);
    let whole = web_sys::Response::new_with_opt_readable_stream(Some(&stream)).map_err(error)?;
    let bytes = JsFuture::from(whole.array_buffer().map_err(error)?)
        .await
        .map_err(error)?;
    Ok(js_sys::Uint8Array::new(&bytes).to_vec())
}

/// Whether the page is one of several on a split screen, which share a graphics card.
pub fn is_split() -> bool {
    web_sys::window().is_some_and(|window| window.parent().ok().flatten() != Some(window.clone()))
}

/// Both views load and draw while the split-screen host holds the clock at the start.
pub fn waiting() -> bool {
    web_sys::window()
        .and_then(|window| js_sys::Reflect::get(&window, &"splitWaiting".into()).ok())
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

const SLOW: &str = "siege.slow";

fn session() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

/// Whether the page was found to draw slowly before, since its tab was opened.
pub fn is_slow() -> bool {
    session().is_some_and(|session| matches!(session.get_item(SLOW), Ok(Some(_))))
}

pub fn remember_slow() {
    if let Some(session) = session() {
        let _ = session.set_item(SLOW, "yes");
    }
}
