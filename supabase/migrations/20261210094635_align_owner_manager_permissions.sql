alter policy profiles_read on public.profiles to authenticated
using ((select auguri_private.inventory_role_for_user()) is not null and
  (id = (select auth.uid()) or (select auguri_private.inventory_role_for_user()) >= 'manager'));

alter policy owner_reads_account_access_log on public.account_access_log to authenticated
using ((select auguri_private.inventory_role_for_user()) >= 'manager');

create or replace function auguri_private.set_team_access(p_profile uuid, p_active boolean)
returns boolean language plpgsql security definer set search_path = ''
as $$
declare
  previous boolean;
begin
  if not coalesce(auguri_private.inventory_role_for_user() >= 'manager',false) then
    raise exception 'Manager or owner access required' using errcode='42501';
  end if;
  if p_active is null or p_profile = auth.uid() then
    raise exception 'Choose another account and an access status' using errcode='22023';
  end if;
  select active into previous from public.profiles where id=p_profile and role in ('manager','staff') for update;
  if not found then raise exception 'Manager or staff account not found' using errcode='22023'; end if;
  if previous is distinct from p_active then
    update public.profiles set active=p_active, updated_at=now() where id=p_profile;
    insert into public.account_access_log(actor_id,target_id,active) values (auth.uid(),p_profile,p_active);
  end if;
  return p_active;
end;
$$;
