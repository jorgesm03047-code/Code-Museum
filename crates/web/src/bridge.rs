use code_museum_shared::ExhibitDto;
use js_sys::{Function, Promise, Reflect};
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[derive(Serialize)]
struct MountPayload<'a> {
    room: &'a str,
    quality: &'a str,
    #[serde(rename = "accentColor")]
    accent_color: &'a str,
    exhibits: &'a [ExhibitDto],
}

pub async fn mount_or_update_scene(
    container_id: &str,
    room: &str,
    quality: &str,
    accent_color: &str,
    exhibits: &[ExhibitDto],
) -> Result<bool, String> {
    let bridge = load_bridge().await?;
    let is_webgl_fn = Reflect::get(&bridge, &JsValue::from_str("isWebGLAvailable"))
        .ok()
        .and_then(|v| v.dyn_into::<Function>().ok());

    if let Some(f) = is_webgl_fn {
        let supported = f
            .call0(&bridge)
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !supported {
            return Ok(false);
        }
    }

    let mount_fn = Reflect::get(&bridge, &JsValue::from_str("mountMuseum"))
        .map_err(|_| "CodeMuseum3D.mountMuseum missing".to_string())?
        .dyn_into::<Function>()
        .map_err(|_| "CodeMuseum3D.mountMuseum is not a function".to_string())?;

    let payload = MountPayload {
        room,
        quality,
        accent_color,
        exhibits,
    };
    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;

    let promise = mount_fn
        .call2(
            &bridge,
            &JsValue::from_str(container_id),
            &JsValue::from_str(&json),
        )
        .map_err(|e| format!("Failed to invoke mountMuseum: {e:?}"))?
        .dyn_into::<Promise>()
        .map_err(|_| "mountMuseum did not return a Promise".to_string())?;

    let result = JsFuture::from(promise)
        .await
        .map_err(|e| format!("3D museum mount rejected: {e:?}"))?;

    let ok = Reflect::get(&result, &JsValue::from_str("ok"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    Ok(ok)
}

pub fn call_bridge_void(method: &str) {
    let Some(bridge) = get_loaded_bridge() else {
        return;
    };
    if let Ok(val) = Reflect::get(&bridge, &JsValue::from_str(method)) {
        if let Ok(func) = val.dyn_into::<Function>() {
            let _ = func.call0(&bridge);
        }
    }
}

pub fn call_bridge_str(method: &str, arg: &str) {
    let Some(bridge) = get_loaded_bridge() else {
        return;
    };
    if let Ok(val) = Reflect::get(&bridge, &JsValue::from_str(method)) {
        if let Ok(func) = val.dyn_into::<Function>() {
            let _ = func.call1(&bridge, &JsValue::from_str(arg));
        }
    }
}

pub fn call_bridge_bool(method: &str, arg: bool) {
    let Some(bridge) = get_loaded_bridge() else {
        return;
    };
    if let Ok(val) = Reflect::get(&bridge, &JsValue::from_str(method)) {
        if let Ok(func) = val.dyn_into::<Function>() {
            let _ = func.call1(&bridge, &JsValue::from_bool(arg));
        }
    }
}

fn get_loaded_bridge() -> Option<JsValue> {
    let window = web_sys::window()?;
    let val = Reflect::get(&window, &JsValue::from_str("CodeMuseum3D")).ok()?;
    if val.is_undefined() || val.is_null() {
        None
    } else {
        Some(val)
    }
}

async fn load_bridge() -> Result<JsValue, String> {
    if let Some(existing) = get_loaded_bridge() {
        return Ok(existing);
    }
    let window = web_sys::window().ok_or_else(|| "Browser window unavailable".to_string())?;
    let loader = Reflect::get(&window, &JsValue::from_str("__loadCodeMuseum3D"))
        .map_err(|_| "3D loader hook not found".to_string())?
        .dyn_into::<Function>()
        .map_err(|_| "3D loader hook is not callable".to_string())?;

    let promise = loader
        .call0(&window)
        .map_err(|e| format!("Failed to invoke 3D loader: {e:?}"))?
        .dyn_into::<Promise>()
        .map_err(|_| "3D loader did not return a Promise".to_string())?;

    JsFuture::from(promise)
        .await
        .map_err(|e| format!("Failed to load Three.js module: {e:?}"))
}

pub fn read_initial_exhibit_from_url() -> Option<String> {
    let window = web_sys::window()?;
    let path = window.location().pathname().ok()?;
    path.strip_prefix("/exhibit/")
        .map(|s| s.trim_matches('/').to_string())
        .filter(|s| !s.is_empty())
}

pub fn read_initial_profile_from_url() -> Option<String> {
    let window = web_sys::window()?;
    let path = window.location().pathname().ok()?;
    path.strip_prefix("/u/")
        .map(|s| s.trim_matches('/').to_string())
        .filter(|s| !s.is_empty())
}

pub fn copy_text_to_clipboard(text: &str) {
    if let Some(window) = web_sys::window() {
        let clipboard = window.navigator().clipboard();
        let _ = clipboard.write_text(text);
    }
}

pub fn current_origin() -> String {
    web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default()
}

pub fn update_browser_url(path: &str) {
    if let Some(window) = web_sys::window() {
        if let Ok(history) = window.history() {
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(path));
        }
    }
}

pub fn copy_exhibit_share_link(exhibit_id: &str) {
    if let Some(window) = web_sys::window() {
        if let Ok(origin) = window.location().origin() {
            let url = format!("{origin}/exhibit/{exhibit_id}");
            let clipboard = window.navigator().clipboard();
            let _ = clipboard.write_text(&url);
        }
    }
}
