create type public.inventory_role as enum ('staff', 'manager', 'owner');
create type public.stock_unit as enum ('g', 'kg', 'ml', 'l', 'pcs');
create type public.category_kind as enum ('ingredient', 'material', 'packaging', 'cleaning');

create table public.profiles (
  id uuid primary key references auth.users(id),
  full_name text not null check (length(trim(full_name)) between 1 and 120),
  role public.inventory_role not null default 'staff',
  active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table public.locations (
  id uuid primary key default gen_random_uuid(),
  name text not null unique check (length(trim(name)) between 1 and 120),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table public.categories (
  id uuid primary key default gen_random_uuid(),
  name text not null unique check (length(trim(name)) between 1 and 120),
  kind public.category_kind not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table public.items (
  id uuid primary key default gen_random_uuid(),
  name text not null check (length(trim(name)) between 1 and 120),
  sku text unique,
  category_id uuid not null references public.categories,
  base_unit public.stock_unit not null,
  reorder_level numeric(15,3) not null default 0 check (reorder_level >= 0),
  par_level numeric(15,3) not null default 0 check (par_level >= reorder_level),
  default_location_id uuid not null references public.locations,
  shelf_life_days integer check (shelf_life_days > 0),
  track_expiry boolean not null default false,
  cost_per_base_unit_centavos bigint not null default 0 check (cost_per_base_unit_centavos >= 0),
  archived_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create or replace function public.inventory_role_for_user()
returns public.inventory_role
language sql stable security definer set search_path = ''
as $$
  select role from public.profiles where id = auth.uid() and active;
$$;

revoke all on function public.inventory_role_for_user() from public;
grant execute on function public.inventory_role_for_user() to authenticated;

alter table public.profiles enable row level security;
alter table public.locations enable row level security;
alter table public.categories enable row level security;
alter table public.items enable row level security;

revoke all on public.profiles, public.locations, public.categories, public.items from anon, authenticated;
grant select on public.profiles, public.locations, public.categories, public.items to authenticated;
grant insert, update on public.items, public.categories, public.locations to authenticated;

create policy profiles_read on public.profiles for select to authenticated
using ((select public.inventory_role_for_user()) is not null and
       (id = (select auth.uid()) or (select public.inventory_role_for_user()) = 'owner'));

create policy items_read on public.items for select to authenticated
using ((select public.inventory_role_for_user()) is not null);
create policy items_insert on public.items for insert to authenticated
with check ((select public.inventory_role_for_user()) >= 'manager');
create policy items_update on public.items for update to authenticated
using ((select public.inventory_role_for_user()) >= 'manager')
with check ((select public.inventory_role_for_user()) >= 'manager');

create policy locations_read on public.locations for select to authenticated
using ((select public.inventory_role_for_user()) is not null);
create policy locations_insert on public.locations for insert to authenticated
with check ((select public.inventory_role_for_user()) >= 'manager');
create policy locations_update on public.locations for update to authenticated
using ((select public.inventory_role_for_user()) >= 'manager')
with check ((select public.inventory_role_for_user()) >= 'manager');

create policy categories_read on public.categories for select to authenticated
using ((select public.inventory_role_for_user()) is not null);
create policy categories_insert on public.categories for insert to authenticated
with check ((select public.inventory_role_for_user()) >= 'manager');
create policy categories_update on public.categories for update to authenticated
using ((select public.inventory_role_for_user()) >= 'manager')
with check ((select public.inventory_role_for_user()) >= 'manager');

insert into public.locations (name) values ('Kitchen'), ('Cafe/Bar'), ('Dry Storage'), ('Cold Storage');

insert into public.categories (name, kind) values
  ('Coffee and tea', 'ingredient'), ('Dairy and alternatives', 'ingredient'),
  ('Syrups and sauces', 'ingredient'), ('Baking', 'ingredient'),
  ('Produce', 'ingredient'), ('Service supplies', 'material'),
  ('Takeaway packaging', 'packaging'), ('Cleaning supplies', 'cleaning');
