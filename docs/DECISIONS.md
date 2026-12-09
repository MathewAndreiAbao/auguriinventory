# Decisions

- Use Vercel's [official Rust runtime](https://vercel.com/docs/functions/runtimes/rust) with `vercel_runtime` 2.x and an explicit workspace-root binary for each route. The community builder is unnecessary with this runtime.
- Serve the Trunk-generated browser WASM and assets from the configured Vercel output directory. The build script provisions the web toolchain. Validate the combined build on Vercel. If the hosted toolchain fails, run [Vercel Build](https://vercel.com/docs/cli/build) on Linux CI and upload the prebuilt output.
- Track stock quantities to three decimal places. Priority for status is Out, Expired, Low, Expiring, Overstock, then OK. Parallel expiry alerts will surface expiry independently of quantity status.
- The health endpoint currently checks function availability. Add a database readiness check once the Supabase integration exists.
