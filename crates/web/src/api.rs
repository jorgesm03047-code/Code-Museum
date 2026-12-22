use code_museum_shared::{
    ApiErrorResponse, CollectionDto, CreateCollectionRequest, ExhibitDto, ImportProfileResponse,
    ImportProjectRequest, ImportProjectResponse, MuseumDto, MuseumOverviewResponse,
    RepoFileContentResponse, RepoTreeResponse, UpdateExhibitRequest, UpdateMuseumRequest,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Headers, Request, RequestInit, RequestMode, Response};

pub async fn fetch_museum_overview(museum_id: &str) -> Result<MuseumOverviewResponse, String> {
    get_json(&format!("/api/v1/museums/{museum_id}")).await
}

pub async fn import_github_repository(
    req: &ImportProjectRequest,
) -> Result<ImportProjectResponse, String> {
    send_json("POST", "/api/v1/projects/import", req, None).await
}

pub async fn sync_project_metadata(project_id: &str) -> Result<ImportProjectResponse, String> {
    send_empty("POST", &format!("/api/v1/projects/{project_id}/sync"), None).await
}

pub async fn update_museum_settings(
    museum_id: &str,
    req: &UpdateMuseumRequest,
    admin_token: &str,
) -> Result<MuseumDto, String> {
    send_json(
        "PATCH",
        &format!("/api/v1/museums/{museum_id}"),
        req,
        Some(admin_token),
    )
    .await
}

pub async fn update_exhibit_settings(
    exhibit_id: &str,
    req: &UpdateExhibitRequest,
    admin_token: &str,
) -> Result<ExhibitDto, String> {
    send_json(
        "PATCH",
        &format!("/api/v1/exhibits/{exhibit_id}"),
        req,
        Some(admin_token),
    )
    .await
}

pub async fn create_collection(
    req: &CreateCollectionRequest,
    admin_token: &str,
) -> Result<CollectionDto, String> {
    send_json("POST", "/api/v1/collections", req, Some(admin_token)).await
}

pub async fn import_github_profile(username: &str) -> Result<ImportProfileResponse, String> {
    send_empty(
        "POST",
        &format!("/api/v1/profiles/{}/import", username.trim()),
        None,
    )
    .await
}

pub async fn fetch_project_tree(project_id: &str, path: &str) -> Result<RepoTreeResponse, String> {
    let url = if path.is_empty() {
        format!("/api/v1/projects/{project_id}/tree")
    } else {
        format!(
            "/api/v1/projects/{project_id}/tree?path={}",
            js_sys::encode_uri_component(path)
        )
    };
    get_json(&url).await
}

pub async fn fetch_project_file(
    project_id: &str,
    path: &str,
) -> Result<RepoFileContentResponse, String> {
    let url = format!(
        "/api/v1/projects/{project_id}/file?path={}",
        js_sys::encode_uri_component(path)
    );
    get_json(&url).await
}

async fn get_json<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    let opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::SameOrigin);
    execute_request(url, &opts).await
}

async fn send_json<B: Serialize, T: DeserializeOwned>(
    method: &str,
    url: &str,
    body: &B,
    bearer_token: Option<&str>,
) -> Result<T, String> {
    let opts = RequestInit::new();
    opts.set_method(method);
    opts.set_mode(RequestMode::SameOrigin);

    let json = serde_json::to_string(body).map_err(|e| e.to_string())?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&json));

    let headers = Headers::new().map_err(|_| "Failed to construct headers".to_string())?;
    headers
        .set("Content-Type", "application/json")
        .map_err(|_| "Failed to set Content-Type".to_string())?;
    if let Some(tok) = bearer_token.filter(|t| !t.trim().is_empty()) {
        headers
            .set("Authorization", &format!("Bearer {}", tok.trim()))
            .map_err(|_| "Failed to set Authorization".to_string())?;
    }
    opts.set_headers(&headers);

    execute_request(url, &opts).await
}

async fn send_empty<T: DeserializeOwned>(
    method: &str,
    url: &str,
    bearer_token: Option<&str>,
) -> Result<T, String> {
    let opts = RequestInit::new();
    opts.set_method(method);
    opts.set_mode(RequestMode::SameOrigin);

    if let Some(tok) = bearer_token.filter(|t| !t.trim().is_empty()) {
        let headers = Headers::new().map_err(|_| "Failed to construct headers".to_string())?;
        headers
            .set("Authorization", &format!("Bearer {}", tok.trim()))
            .map_err(|_| "Failed to set Authorization".to_string())?;
        opts.set_headers(&headers);
    }

    execute_request(url, &opts).await
}

async fn execute_request<T: DeserializeOwned>(url: &str, opts: &RequestInit) -> Result<T, String> {
    let window = web_sys::window().ok_or_else(|| "Browser window unavailable".to_string())?;
    let request = Request::new_with_str_and_init(url, opts)
        .map_err(|e| format!("Failed to create request: {e:?}"))?;

    let resp_val = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("Network request failed: {e:?}"))?;

    let resp: Response = resp_val
        .dyn_into()
        .map_err(|_| "Invalid fetch response object".to_string())?;

    let text_promise = resp
        .text()
        .map_err(|_| "Failed to read response text".to_string())?;
    let text_val = JsFuture::from(text_promise)
        .await
        .map_err(|_| "Failed to resolve response body".to_string())?;
    let text = text_val.as_string().unwrap_or_default();

    if !resp.ok() {
        if let Ok(err) = serde_json::from_str::<ApiErrorResponse>(&text) {
            return Err(format!("{} ({})", err.message, err.code));
        }
        return Err(format!("Request failed with HTTP {}", resp.status()));
    }

    serde_json::from_str::<T>(&text).map_err(|e| format!("Failed to parse server response: {e}"))
}
