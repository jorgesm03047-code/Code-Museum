use code_museum_shared::ApiErrorResponse;
use worker::{Env, Request, Response};

pub fn is_admin_editing_enabled(env: &Env) -> bool {
    env.secret("MUSEUM_ADMIN_TOKEN")
        .ok()
        .map(|s| !s.to_string().trim().is_empty())
        .unwrap_or(false)
}

/// Validates Bearer token against the Cloudflare Worker secret `MUSEUM_ADMIN_TOKEN`.
/// When the secret is unset, public write operations for museum editing are disabled.
pub fn require_admin_auth(req: &Request, env: &Env) -> Result<(), Response> {
    let expected = match env.secret("MUSEUM_ADMIN_TOKEN") {
        Ok(secret) => {
            let value = secret.to_string();
            if value.trim().is_empty() {
                return Err(json_error(
                    403,
                    "ADMIN_AUTH_NOT_CONFIGURED",
                    "Museum editing is disabled because MUSEUM_ADMIN_TOKEN is not configured.",
                ));
            }
            value
        }
        Err(_) => {
            return Err(json_error(
                403,
                "ADMIN_AUTH_NOT_CONFIGURED",
                "Museum editing is disabled because MUSEUM_ADMIN_TOKEN is not configured.",
            ));
        }
    };

    let header = req
        .headers()
        .get("Authorization")
        .ok()
        .flatten()
        .unwrap_or_default();

    let provided = header.strip_prefix("Bearer ").unwrap_or("").trim();
    if provided.is_empty() || !constant_time_eq(provided.as_bytes(), expected.trim().as_bytes()) {
        return Err(json_error(
            401,
            "UNAUTHORIZED",
            "Valid curator Bearer token is required for this operation.",
        ));
    }

    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn json_error(status: u16, code: &str, message: &str) -> Response {
    let payload = ApiErrorResponse {
        code: code.to_string(),
        message: message.to_string(),
    };
    let body = serde_json::to_string(&payload).unwrap_or_else(|_| {
        r#"{"code":"INTERNAL_ERROR","message":"Failed to serialize error"}"#.to_string()
    });
    Response::ok(body)
        .map(|r| r.with_status(status))
        .unwrap_or_else(|_| Response::error(message, status).unwrap())
}
