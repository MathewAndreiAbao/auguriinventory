create schema if not exists auguri_private;
revoke all on schema auguri_private from public, anon;
grant usage on schema auguri_private to authenticated;

alter function public.inventory_role_for_user() set schema auguri_private;
revoke all on function auguri_private.inventory_role_for_user() from public, anon;
grant execute on function auguri_private.inventory_role_for_user() to authenticated;
