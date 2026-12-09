create table public.stock_movements (
  id uuid primary key default gen_random_uuid(),
  client_uuid uuid not null,
  line smallint not null,
  item_id uuid not null references public.items,
  location_id uuid not null references public.locations,
  kind text not null check (kind in ('receive','use','waste','transfer_out','transfer_in')),
  quantity numeric(15,3) not null,
  created_by uuid not null references public.profiles,
  created_at timestamptz not null default now(),
  unique(client_uuid, line),
  check ((quantity > 0 and kind in ('receive','transfer_in')) or
         (quantity < 0 and kind in ('use','waste','transfer_out')))
);
create index stock_movements_balance_idx on public.stock_movements(item_id, location_id);
alter table public.stock_movements enable row level security;
revoke all on public.stock_movements from public, anon, authenticated;
grant select on public.stock_movements to authenticated;
create policy stock_movements_read on public.stock_movements for select to authenticated
using ((select auguri_private.inventory_role_for_user()) is not null);

create function auguri_private.prevent_stock_movement_change()
returns trigger language plpgsql set search_path = '' as $$
begin
  raise exception 'Stock movements are append-only' using errcode = '55000';
end;
$$;
create trigger stock_movements_immutable
before update or delete on public.stock_movements
for each row execute function auguri_private.prevent_stock_movement_change();

create view public.v_current_stock with (security_invoker = true) as
select item_id, location_id, sum(quantity) as quantity
from public.stock_movements group by item_id, location_id;
revoke all on public.v_current_stock from public, anon, authenticated;
grant select on public.v_current_stock to authenticated;

create function auguri_private.record_stock_action(
  p_request uuid, p_item uuid, p_location uuid, p_kind text,
  p_quantity numeric, p_destination uuid
) returns uuid language plpgsql security definer set search_path = '' as $$
declare
  actor uuid := auth.uid();
  movement public.stock_movements%rowtype;
  destination uuid;
  balance numeric;
begin
  if actor is null or auguri_private.inventory_role_for_user() is null then
    raise exception 'Active inventory account required' using errcode = '42501';
  end if;
  if p_request is null or p_item is null or p_location is null
     or p_kind is null or p_kind not in ('receive','use','waste','transfer')
     or p_quantity is null or p_quantity <= 0 or p_quantity >= 1000000000000
     or p_quantity <> round(p_quantity, 3)
     or (p_kind = 'transfer' and (p_destination is null or p_destination = p_location))
     or (p_kind <> 'transfer' and p_destination is not null) then
    raise exception 'Invalid stock action' using errcode = '22023';
  end if;
  perform pg_advisory_xact_lock(14501, hashtext(p_request::text));
  select * into movement from public.stock_movements where client_uuid = p_request and line = 1;
  if found then
    select location_id into destination from public.stock_movements where client_uuid = p_request and line = 2;
    if movement.created_by <> actor or movement.item_id <> p_item or movement.location_id <> p_location
       or abs(movement.quantity) <> p_quantity or destination is distinct from p_destination
       or movement.kind <> (case when p_kind = 'transfer' then 'transfer_out' else p_kind end) then
      raise exception 'Request ID already used for a different action' using errcode = '23505';
    end if;
    return movement.id;
  end if;
  perform 1 from public.items where id = p_item and archived_at is null for update;
  if not found then
    raise exception 'Active item not found' using errcode = '22023';
  end if;
  if p_kind <> 'receive' then
    select coalesce(sum(quantity),0) into balance from public.stock_movements
      where item_id = p_item and location_id = p_location;
    if balance < p_quantity then
      raise exception 'Insufficient stock' using errcode = '23514';
    end if;
  end if;
  insert into public.stock_movements(client_uuid,line,item_id,location_id,kind,quantity,created_by)
  values (p_request,1,p_item,p_location,
    case when p_kind = 'transfer' then 'transfer_out' else p_kind end,
    case when p_kind = 'receive' then p_quantity else -p_quantity end,actor)
  returning * into movement;
  if p_kind = 'transfer' then
    insert into public.stock_movements(client_uuid,line,item_id,location_id,kind,quantity,created_by)
    values (p_request,2,p_item,p_destination,'transfer_in',p_quantity,actor);
  end if;
  return movement.id;
end;
$$;
revoke all on function auguri_private.record_stock_action(uuid,uuid,uuid,text,numeric,uuid) from public, anon;
grant execute on function auguri_private.record_stock_action(uuid,uuid,uuid,text,numeric,uuid) to authenticated;

create function public.record_stock_action(
  p_request uuid, p_item uuid, p_location uuid, p_kind text,
  p_quantity numeric, p_destination uuid default null
) returns uuid language sql security invoker set search_path = '' as $$
  select auguri_private.record_stock_action(p_request,p_item,p_location,p_kind,p_quantity,p_destination);
$$;
revoke all on function public.record_stock_action(uuid,uuid,uuid,text,numeric,uuid) from public, anon;
grant execute on function public.record_stock_action(uuid,uuid,uuid,text,numeric,uuid) to authenticated;
