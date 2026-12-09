create table public.delivery_receipts (
  movement_id uuid primary key references public.stock_movements,
  supplier_name text not null,
  invoice_number text,
  expires_on date,
  cost_centavos bigint not null check (cost_centavos >= 0)
);
alter table public.delivery_receipts enable row level security;
revoke all on public.delivery_receipts from public, anon, authenticated;
grant select on public.delivery_receipts to authenticated;
create policy delivery_receipts_read on public.delivery_receipts for select to authenticated
using ((select auguri_private.inventory_role_for_user()) is not null);

create function auguri_private.receive_stock_delivery(
  request_id uuid, item_id uuid, location_id uuid, quantity numeric,
  supplier text, invoice text, expiry date, cost bigint
) returns uuid language plpgsql security definer set search_path = '' as $$
declare
  receipt_id uuid;
  receipt public.delivery_receipts%rowtype;
begin
  if coalesce(length(trim(supplier)),0) not between 1 and 120
     or length(invoice) > 120 or cost is null or cost < 0 then
    raise exception 'Invalid delivery details' using errcode = '22023';
  end if;
  receipt_id := auguri_private.record_stock_action(request_id,item_id,location_id,'receive',quantity,null);
  select d.* into receipt from public.delivery_receipts d where d.movement_id=receipt_id;
  if not found then
    insert into public.delivery_receipts values (receipt_id,trim(supplier),nullif(trim(invoice),''),expiry,cost);
  elsif (receipt.supplier_name,receipt.invoice_number,receipt.expires_on,receipt.cost_centavos)
    is distinct from (trim(supplier),nullif(trim(invoice),''),expiry,cost) then
    raise exception 'Request ID already used for a different delivery' using errcode = '23505';
  end if;
  return receipt_id;
end;
$$;

create function public.receive_stock_delivery(
  request_id uuid, item_id uuid, location_id uuid, quantity numeric,
  supplier text, invoice text, expiry date, cost bigint
) returns uuid language sql set search_path = '' as $$
  select auguri_private.receive_stock_delivery(request_id,item_id,location_id,quantity,supplier,invoice,expiry,cost);
$$;
revoke all on function auguri_private.receive_stock_delivery(uuid,uuid,uuid,numeric,text,text,date,bigint) from public, anon;
revoke all on function public.receive_stock_delivery(uuid,uuid,uuid,numeric,text,text,date,bigint) from public, anon;
grant execute on function auguri_private.receive_stock_delivery(uuid,uuid,uuid,numeric,text,text,date,bigint) to authenticated;
grant execute on function public.receive_stock_delivery(uuid,uuid,uuid,numeric,text,text,date,bigint) to authenticated;

create table public.stock_counts (
  id uuid primary key default gen_random_uuid(),
  item_id uuid not null references public.items,
  location_id uuid not null references public.locations,
  expected numeric not null,
  counted numeric(15,3) not null check (counted >= 0),
  submitted_by uuid not null references public.profiles default auth.uid(),
  submitted_at timestamptz not null default now(),
  approved_by uuid references public.profiles,
  approved_at timestamptz
);
alter table public.stock_counts enable row level security;
revoke all on public.stock_counts from public, anon, authenticated;
grant select on public.stock_counts to authenticated;
create policy stock_counts_read on public.stock_counts for select to authenticated
using ((select auguri_private.inventory_role_for_user()) >= 'manager' or
      ((select auguri_private.inventory_role_for_user()) is not null and submitted_by=(select auth.uid())));

alter table public.stock_movements drop constraint stock_movements_kind_check;
alter table public.stock_movements drop constraint stock_movements_check;
alter table public.stock_movements add check (kind in ('receive','use','waste','transfer_out','transfer_in','count_correction'));
alter table public.stock_movements add check ((quantity > 0 and kind in ('receive','transfer_in')) or
  (quantity < 0 and kind in ('use','waste','transfer_out')) or (quantity <> 0 and kind='count_correction'));

create function auguri_private.submit_stock_count(p_item uuid,p_location uuid,p_counted numeric)
returns uuid language plpgsql security definer set search_path = '' as $$
declare
  count_id uuid;
begin
  if auguri_private.inventory_role_for_user() is null then raise exception 'Active account required' using errcode='42501'; end if;
  if p_counted is null or p_counted < 0 or p_counted >= 1000000000000 or p_counted <> round(p_counted,3) then
    raise exception 'Invalid counted quantity' using errcode='22023';
  end if;
  perform 1 from public.items where id=p_item and archived_at is null for update;
  if not found then raise exception 'Active item required' using errcode='22023'; end if;
  insert into public.stock_counts(item_id,location_id,expected,counted)
  values (p_item,p_location,(select coalesce(sum(quantity),0) from public.stock_movements where item_id=p_item and location_id=p_location),p_counted)
  returning id into count_id;
  return count_id;
end;
$$;

create function auguri_private.approve_stock_count(p_id uuid)
returns uuid language plpgsql security definer set search_path = '' as $$
declare
  entry public.stock_counts%rowtype;
  balance numeric;
begin
  if not coalesce(auguri_private.inventory_role_for_user() >= 'manager',false) then
    raise exception 'Manager account required' using errcode='42501';
  end if;
  select * into entry from public.stock_counts where id=p_id for update;
  if not found then raise exception 'Count not found' using errcode='22023'; end if;
  if entry.approved_at is not null then return p_id; end if;
  perform 1 from public.items where id=entry.item_id and archived_at is null for update;
  if not found then raise exception 'Active item required' using errcode='22023'; end if;
  select coalesce(sum(quantity),0) into balance from public.stock_movements
    where item_id=entry.item_id and location_id=entry.location_id;
  if balance <> entry.expected or exists (
    select 1 from public.stock_movements where item_id=entry.item_id and location_id=entry.location_id
    and created_at >= entry.submitted_at
  ) then raise exception 'Stock changed. Submit a new count.' using errcode='40001'; end if;
  if entry.counted <> balance then
    insert into public.stock_movements(client_uuid,line,item_id,location_id,kind,quantity,created_by)
    values (gen_random_uuid(),1,entry.item_id,entry.location_id,'count_correction',entry.counted-balance,auth.uid());
  end if;
  update public.stock_counts set approved_by=auth.uid(), approved_at=now() where id=p_id;
  return p_id;
end;
$$;

create function public.submit_stock_count(p_item uuid,p_location uuid,p_counted numeric)
returns uuid language sql set search_path = '' as $$
  select auguri_private.submit_stock_count(p_item,p_location,p_counted);
$$;
create function public.approve_stock_count(p_id uuid)
returns uuid language sql set search_path = '' as $$
  select auguri_private.approve_stock_count(p_id);
$$;
revoke all on function public.submit_stock_count(uuid,uuid,numeric), public.approve_stock_count(uuid),
  auguri_private.submit_stock_count(uuid,uuid,numeric), auguri_private.approve_stock_count(uuid) from public, anon;
grant execute on function public.submit_stock_count(uuid,uuid,numeric), public.approve_stock_count(uuid),
  auguri_private.submit_stock_count(uuid,uuid,numeric), auguri_private.approve_stock_count(uuid) to authenticated;
