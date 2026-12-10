alter table public.items add column selling_price_centavos bigint check (selling_price_centavos >= 0),
  add column drawer_number text check (length(drawer_number) <= 40);

create function public.inventory_period(p_start date default null, p_end date default null)
returns table (
  item_id uuid, product_name text, base_unit public.stock_unit, drawer_number text,
  opening numeric, stock_in numeric, stock_out numeric, adjustments numeric, closing numeric,
  reorder_level numeric, reorder_required boolean, cost_centavos numeric, value_centavos numeric
)
language sql stable security invoker set search_path = ''
as $$
  with daily as (
    select m.item_id, m.kind, m.quantity, (m.created_at at time zone 'Asia/Manila')::date as business_date
    from public.stock_movements m
    where p_end is null or m.created_at < ((p_end + 1)::timestamp at time zone 'Asia/Manila')
  ), totals as (
    select d.item_id,
      coalesce(sum(d.quantity) filter (where d.business_date < p_start),0) as opening,
      coalesce(sum(d.quantity) filter (where d.kind='receive' and (p_start is null or d.business_date >= p_start)),0) as stock_in,
      coalesce(-sum(d.quantity) filter (where d.kind in ('use','waste') and (p_start is null or d.business_date >= p_start)),0) as stock_out,
      coalesce(sum(d.quantity) filter (where d.kind='count_correction' and (p_start is null or d.business_date >= p_start)),0) as adjustments,
      sum(d.quantity) as closing
    from daily d group by d.item_id
  )
  select i.id,i.name,i.base_unit,i.drawer_number,coalesce(t.opening,0),coalesce(t.stock_in,0),
    coalesce(t.stock_out,0),coalesce(t.adjustments,0),coalesce(t.closing,0),i.reorder_level,
    coalesce(t.closing,0) <= i.reorder_level,
    round(coalesce(t.closing,0) * i.cost_per_base_unit_centavos),
    case when i.selling_price_centavos is not null then round(coalesce(t.closing,0) * i.selling_price_centavos) end
  from public.items i left join totals t on t.item_id=i.id
  where (p_start is null or p_end is null or p_start <= p_end)
    and (i.archived_at is null or t.item_id is not null)
  order by i.name,i.id;
$$;
revoke all on function public.inventory_period(date,date) from public, anon;
grant execute on function public.inventory_period(date,date) to authenticated;
