#![forbid(unsafe_code)]

use vercel_runtime::{Error, run, service_fn};

#[tokio::main]
async fn main() -> Result<(), Error> {
    run(service_fn(auguri_api::health)).await
}
