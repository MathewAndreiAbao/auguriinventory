create table public.account_access_log (
  id uuid primary key default gen_random_uuid(),
  actor_id uuid not null references public.profiles,
  target_id uuid not null references public.profiles,
  active boolean not null,
  changed_at timestamptz not null default now()
);
alter table public.account_access_log enable row level security;
revoke all on public.account_access_log from public, anon, authenticated;
grant select on public.account_access_log to authenticated;
create policy owner_reads_account_access_log on public.account_access_log for select to authenticated
using ((select auguri_private.inventory_role_for_user()) = 'owner');

create function auguri_private.set_team_access(p_profile uuid, p_active boolean)
returns boolean language plpgsql security definer set search_path = ''
as $$
declare
  previous boolean;
begin
  if not coalesce(auguri_private.inventory_role_for_user() = 'owner',false) then
    raise exception 'Only the owner can manage account access' using errcode='42501';
  end if;
  if p_active is null then raise exception 'Access status is required' using errcode='22023'; end if;
  select active into previous from public.profiles where id=p_profile and role in ('manager','staff') for update;
  if not found then raise exception 'Manager or staff account not found' using errcode='22023'; end if;
  if previous is distinct from p_active then
    update public.profiles set active=p_active, updated_at=now() where id=p_profile;
    insert into public.account_access_log(actor_id,target_id,active) values (auth.uid(),p_profile,p_active);
  end if;
  return p_active;
end;
$$;
create function public.set_team_access(p_profile uuid, p_active boolean)
returns boolean language sql security invoker set search_path = '' as $$
  select auguri_private.set_team_access(p_profile,p_active);
$$;
revoke all on function public.set_team_access(uuid,boolean), auguri_private.set_team_access(uuid,boolean) from public, anon;
grant execute on function public.set_team_access(uuid,boolean), auguri_private.set_team_access(uuid,boolean) to authenticated;
