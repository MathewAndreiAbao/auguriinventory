#![forbid(unsafe_code)]

use serde_json::{Value, json};
use vercel_runtime::{Error, Request};

pub async fn health(_request: Request) -> Result<Value, Error> {
    Ok(json!({ "status": "ok", "service": "auguri-inventory" }))
}
