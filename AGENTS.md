# Auguri Cafe inventory

Run cargo fmt, workspace Clippy and tests, and the Trunk build before merging. Keep API entrypoints thin. Put stock writes in transactional Postgres functions and enforce access in RLS. Keep secrets out of source and the browser. Use integer centavos and preserve decimal quantity precision. Use Asia/Manila for business dates.
