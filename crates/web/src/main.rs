#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod web {
    use gloo_net::http::Request;
    use leptos::{prelude::*, task::spawn_local};
    use serde_json::{Value, json};

    const URL: &str = "https://xlgfdojzriwxxafqevol.supabase.co";
    const KEY: &str = "sb_publishable_qg0LVE3Qwrfwz9MQJzRphg_q-StbuyX";

    async fn request(path: &str, token: &str, body: Option<Value>) -> Result<Value, String> {
        let url = format!("{URL}{path}");
        let mut request = if body.is_some() { Request::post(&url).header("Prefer", "return=representation") } else { Request::get(&url) };
        request = request.header("apikey", KEY);
        if !token.is_empty() {
            request = request.header("Authorization", &format!("Bearer {token}"));
        }
        let response = match body {
            Some(body) => request.json(&body).map_err(|error| error.to_string())?.send().await,
            None => request.send().await,
        }.map_err(|_| "Could not connect to Supabase.".to_owned())?;
        let status = response.status();
        if status == 204 { return Ok(Value::Null); }
        let data: Value = response.json().await.map_err(|_| "Unexpected response.".to_owned())?;
        if status >= 400 {
            return Err(data["message"].as_str().or(data["msg"].as_str())
                .unwrap_or("The request could not be completed.").to_owned());
        }
        Ok(data)
    }

    fn field<'a>(row: &'a Value, name: &str) -> &'a str {
        row[name].as_str().unwrap_or_default()
    }

    fn rows(data: Value) -> Vec<Value> {
        data.as_array().cloned().unwrap_or_default()
    }

    async fn refresh(token: &str, inventory: RwSignal<Vec<Value>>, items: RwSignal<Vec<Value>>,
        locations: RwSignal<Vec<Value>>, counts: RwSignal<Vec<Value>>, deliveries: RwSignal<Vec<Value>>, report: RwSignal<Vec<Value>>) -> Result<(), String> {
        let catalog = rows(request("/rest/v1/items?select=id,sku,name,base_unit,stock_unit_label,default_location_id,drawer_number,reorder_level,cost_per_base_unit_centavos,selling_price_centavos&archived_at=is.null&order=name", token, None).await?);
        let places = rows(request("/rest/v1/locations?select=id,name&order=name", token, None).await?);
        let stock = rows(request("/rest/v1/v_current_stock?select=*", token, None).await?);
        let submitted = rows(request("/rest/v1/stock_counts?select=*&order=submitted_at.desc&limit=40", token, None).await?);
        let receipts = rows(request("/rest/v1/delivery_receipts?select=*,stock_movements(item_id,quantity)&order=expires_on.asc.nullslast&limit=100", token, None).await?);
        report.set(rows(request("/rest/v1/rpc/inventory_period", token, Some(json!({}))).await?));
        items.set(catalog);
        locations.set(places);
        inventory.set(stock);
        counts.set(submitted);
        deliveries.set(receipts);
        Ok(())
    }

    fn name(rows: &[Value], id: &str) -> String {
        rows.iter().find(|row| field(row, "id") == id)
            .map(|row| field(row, "name").to_owned()).unwrap_or_else(|| "Unknown".into())
    }

    fn list_controls(placeholder: &'static str, query: RwSignal<String>, order: RwSignal<String>) -> impl IntoView {
        view! {
            <div class="list-controls">
                <label>"Search"<input type="search" placeholder=placeholder prop:value=move || query.get()
                    on:input=move |event| query.set(event_target_value(&event))
                    on:keydown=move |event| { if event.key()=="Enter" { event.prevent_default(); } }/></label>
                <label>"Sort by"<select prop:value=move || order.get() on:change=move |event| order.set(event_target_value(&event))>
                    <option value="asc">"Name A–Z"</option><option value="desc">"Name Z–A"</option>
                    <option value="original">"Original order"</option>
                </select></label>
            </div>
        }
    }

    fn search_key(value: &str) -> String {
        let separated = value.to_lowercase().chars().map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        }).collect::<String>();
        separated.split_whitespace().map(|word| match word {
            "rubusta" => "robusta",
            "nutela" => "nutella",
            "healty" => "healthy",
            "milke" => "milk",
            "condense" => "condensed",
            "evap" => "evaporated",
            "lata" => "can",
            "bote" => "bottle",
            other => other,
        }).collect::<Vec<_>>().join(" ")
    }

    fn stock_unit(row: &Value) -> &str {
        row["stock_unit_label"].as_str().unwrap_or_else(|| field(row,"base_unit"))
    }

    fn item_unit(items: &[Value], id: &str) -> String {
        items.iter().find(|row| field(row,"id")==id).map(stock_unit).unwrap_or("").to_owned()
    }

    fn item_terms(row: &Value) -> String {
        format!("{} {} {}", field(row,"sku"), stock_unit(row), row["drawer_number"].as_str().unwrap_or(""))
    }

    fn find_rows(
        rows: Vec<Value>, query: &str, order: &str,
        display: impl Fn(&Value) -> String, details: impl Fn(&Value) -> String,
    ) -> Vec<Value> {
        let query = search_key(query);
        let compact_query = query.replace(' ',"");
        let terms = query.split_whitespace().collect::<Vec<_>>();
        let mut found = rows.into_iter().filter_map(|row| {
            let label = display(&row).to_lowercase();
            let searchable = search_key(&format!("{label} {}", details(&row)));
            let matches = terms.iter().all(|term| searchable.contains(*term))
                || (!compact_query.is_empty() && searchable.replace(' ',"").contains(compact_query.as_str()));
            matches.then_some((label, row))
        }).collect::<Vec<_>>();
        match order {
            "asc" => found.sort_by(|a,b| a.0.cmp(&b.0)),
            "desc" => found.sort_by(|a,b| b.0.cmp(&a.0)),
            _ => {}
        }
        found.into_iter().map(|(_,row)| row).collect()
    }

    fn centavos(input: &str) -> Option<i64> {
        let (whole, fraction) = input.split_once('.').unwrap_or((input, ""));
        if whole.is_empty() || fraction.len() > 2
            || !whole.bytes().chain(fraction.bytes()).all(|c| c.is_ascii_digit()) {
            return None;
        }
        let fraction = format!("{fraction:0<2}").parse::<i64>().ok()?;
        whole.parse::<i64>().ok()?.checked_mul(100)?.checked_add(fraction)
    }

    fn pesos(value: &Value) -> String {
        value.as_i64().map(|cents| {
            let absolute = cents.unsigned_abs();
            let sign = if cents < 0 { "-" } else { "" };
            format!("{sign}₱{}.{:02}", absolute / 100, absolute % 100)
        }).unwrap_or_else(|| "—".into())
    }

    #[component]
    pub fn App() -> impl IntoView {
        let token = RwSignal::new(String::new());
        let email = RwSignal::new(String::new());
        let password = RwSignal::new(String::new());
        let role = RwSignal::new(String::new());
        let notice = RwSignal::new(String::new());
        let busy = RwSignal::new(false);
        let items = RwSignal::new(Vec::<Value>::new());
        let locations = RwSignal::new(Vec::<Value>::new());
        let stock = RwSignal::new(Vec::<Value>::new());
        let report = RwSignal::new(Vec::<Value>::new());
        let movements = RwSignal::new(Vec::<Value>::new());
        let from = RwSignal::new(String::new());
        let through = RwSignal::new(String::new());
        let drawer = RwSignal::new(String::new());
        let reorder = RwSignal::new(String::new());
        let sale = RwSignal::new(String::new());
        let item_cost = RwSignal::new(String::new());
        let counts = RwSignal::new(Vec::<Value>::new());
        let deliveries = RwSignal::new(Vec::<Value>::new());
        let item = RwSignal::new(String::new());
        let location = RwSignal::new(String::new());
        let destination = RwSignal::new(String::new());
        let action = RwSignal::new("use".to_owned());
        let catalog_open = RwSignal::new(false);
        let active_tab = RwSignal::new("actions");
        let team = RwSignal::new(Vec::<Value>::new());
        let current_profile = RwSignal::new(String::new());
        let more_actions = RwSignal::new(false);
        let quantity = RwSignal::new(String::new());
        let supplier = RwSignal::new(String::new());
        let invoice = RwSignal::new(String::new());
        let expiry = RwSignal::new(String::new());
        let cost = RwSignal::new(String::new());
        let new_item = RwSignal::new(String::new());
        let default_location = RwSignal::new(String::new());
        let unit = RwSignal::new("pcs".to_owned());
        let category = RwSignal::new(String::new());
        let categories = RwSignal::new(Vec::<Value>::new());
        let stock_query = RwSignal::new(String::new());
        let stock_order = RwSignal::new("asc".to_owned());
        let catalog_query = RwSignal::new(String::new());
        let catalog_order = RwSignal::new("asc".to_owned());
        let history_query = RwSignal::new(String::new());
        let history_order = RwSignal::new("original".to_owned());
        let report_query = RwSignal::new(String::new());
        let report_order = RwSignal::new("asc".to_owned());
        let delivery_query = RwSignal::new(String::new());
        let delivery_order = RwSignal::new("original".to_owned());
        let count_query = RwSignal::new(String::new());
        let count_order = RwSignal::new("original".to_owned());
        let team_query = RwSignal::new(String::new());
        let team_order = RwSignal::new("asc".to_owned());
        let picker_query = RwSignal::new(String::new());
        let picker_order = RwSignal::new("asc".to_owned());
        let matching_items = Memo::new(move |_| find_rows(items.get(),&picker_query.get(),&picker_order.get(),
            |row| field(row,"name").to_owned(),item_terms));
        let matching_stock = Memo::new(move |_| {
            let products = items.get();
            let places = locations.get();
            find_rows(stock.get(),&stock_query.get(),&stock_order.get(),|row| name(&products,field(row,"item_id")),
                |row| {
                    let id = field(row,"item_id");
                    let terms = products.iter().find(|product| field(product,"id")==id).map(item_terms).unwrap_or_default();
                    format!("{} {terms}",name(&places,field(row,"location_id")))
                })
        });

        let login = move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            if busy.get_untracked() { return; }
            busy.set(true);
            notice.set("Signing in…".into());
            spawn_local(async move {
                let result = async {
                    let login_email = email.get_untracked().trim().to_ascii_lowercase();
                    let auth_email = match login_email.as_str() {
                        "staff@gmail.com" => "abaomathew91625+auguri-staff@gmail.com",
                        "manager@gmail.com" => "abaomathew91625+auguri-manager@gmail.com",
                        other => other,
                    };
                    let data = request("/auth/v1/token?grant_type=password", "", Some(json!({
                        "email": auth_email, "password": password.get_untracked()
                    }))).await?;
                    let access = field(&data, "access_token").to_owned();
                    let user = field(&data["user"], "id");
                    let profiles = rows(request(&format!("/rest/v1/profiles?select=role,active&id=eq.{user}"), &access, None).await?);
                    let profile = profiles.first().filter(|profile| profile["active"] == true)
                        .ok_or_else(|| "Ask your manager to activate your inventory profile.".to_owned())?;
                    refresh(&access, stock, items, locations, counts, deliveries, report).await?;
                    categories.set(rows(request("/rest/v1/categories?select=id,name&order=name",&access,None).await?));
                    let account_role = field(profile, "role");
                    current_profile.set(user.to_owned());
                    if account_role != "staff" {
                        team.set(rows(request("/rest/v1/profiles?select=id,full_name,role,active&order=role.desc,full_name", &access, None).await?));
                    }
                    active_tab.set(if account_role == "staff" { "actions" } else { "counts" });
                    role.set(account_role.to_owned());
                    token.set(access);
                    Ok::<_, String>(())
                }.await;
                password.set(String::new());
                notice.set(result.err().unwrap_or_default());
                busy.set(false);
            });
        };

        let write = move |path: &'static str, payload: Value| {
            if busy.get_untracked() { return; }
            busy.set(true);
            notice.set("Saving…".into());
            spawn_local(async move {
                let access = token.get_untracked();
                let result = request(path, &access, Some(payload)).await;
                match result {
                    Ok(response) => match refresh(&access, stock, items, locations, counts, deliveries, report).await {
                        Ok(()) => {
                            quantity.set(String::new());
                            from.set(String::new());
                            through.set(String::new());
                            if path.starts_with("/rest/v1/items?") {
                                if let Some(created) = response.as_array().and_then(|rows| rows.first()) {
                                    item.set(field(created, "id").to_owned());
                                    location.set(default_location.get_untracked());
                                    action.set("receive".into());
                                    more_actions.set(false);
                                    catalog_open.set(false);
                                    active_tab.set("actions");
                                }
                                notice.set("Idinagdag ang item. Puwede mo na itong i-restock.".into());
                            } else {
                                notice.set("Saved.".into());
                            }
                        },
                        Err(error) => notice.set(format!("Saved. Refresh failed: {error}")),
                    },
                    Err(error) => notice.set(error),
                }
                busy.set(false);
            });
        };

        let run_report = move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            if busy.get_untracked() { return; }
            let start = from.get_untracked();
            let end = through.get_untracked();
            if !start.is_empty() && !end.is_empty() && start > end {
                notice.set("The start date must be on or before the end date.".into());
                return;
            }
            busy.set(true);
            spawn_local(async move {
                let access = token.get_untracked();
                let result = request("/rest/v1/rpc/inventory_period", &access, Some(json!({
                    "p_start": (!start.is_empty()).then_some(start), "p_end": (!end.is_empty()).then_some(end)
                }))).await;
                match result {
                    Ok(data) => { report.set(rows(data)); notice.set("Report updated.".into()); }
                    Err(error) => notice.set(error),
                }
                busy.set(false);
            });
        };

        let update_access = move |id: String, enabled: bool| {
            if busy.get_untracked() { return; }
            let message = if enabled { "Enable this account?" } else { "Pause this account’s inventory access?" };
            if !web_sys::window().and_then(|window| window.confirm_with_message(message).ok()).unwrap_or(false) {
                return;
            }
            busy.set(true);
            spawn_local(async move {
                let access = token.get_untracked();
                let result = async {
                    request("/rest/v1/rpc/set_team_access", &access, Some(json!({"p_profile":id,"p_active":enabled}))).await?;
                    let updated = request("/rest/v1/profiles?select=id,full_name,role,active&order=role.desc,full_name",&access,None).await?;
                    team.set(rows(updated));
                    Ok::<_,String>(())
                }.await;
                notice.set(result.err().unwrap_or_else(|| "Account access updated.".into()));
                busy.set(false);
            });
        };

        let load_movements = move |_: leptos::ev::MouseEvent| {
            if busy.get_untracked() { return; }
            busy.set(true);
            spawn_local(async move {
                let result = request("/rest/v1/stock_movements?select=item_id,location_id,kind,quantity,created_at&order=created_at.desc,id.desc&limit=100", &token.get_untracked(), None).await;
                match result {
                    Ok(data) => movements.set(rows(data)),
                    Err(error) => notice.set(error),
                }
                busy.set(false);
            });
        };

        let submit = move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            let Ok(amount) = quantity.get_untracked().parse::<f64>() else {
                notice.set("Enter a valid quantity.".into());
                return;
            };
            let mode = action.get_untracked();
            let item_id = item.get_untracked();
            let place = location.get_untracked();
            if mode == "count" {
                write("/rest/v1/rpc/submit_stock_count",json!({"p_item":item_id,"p_location":place,"p_counted":amount}));
                return;
            }
            let Ok(crypto) = web_sys::window().ok_or(()).and_then(|window| window.crypto().map_err(|_| ())) else {
                notice.set("Secure browser connection required.".into());
                return;
            };
            let request_id = crypto.random_uuid();
            if mode == "delivery" {
                let Ok(cents) = cost.get_untracked().parse::<i64>() else {
                    notice.set("Enter the total cost in centavos.".into());
                    return;
                };
                let date = expiry.get_untracked();
                write("/rest/v1/rpc/receive_stock_delivery",json!({"request_id":request_id,
                    "item_id":item_id,"location_id":place,"quantity":amount,"supplier":supplier.get_untracked(),
                    "invoice":invoice.get_untracked(),"expiry":(!date.is_empty()).then_some(date),"cost":cents}));
            } else {
                write("/rest/v1/rpc/record_stock_action",json!({"p_request":request_id,"p_item":item_id,
                    "p_location":place,"p_kind":mode,"p_quantity":amount,
                    "p_destination":(mode=="transfer").then(|| destination.get_untracked())}));
            }
        };

        view! {
            <main>
                <header class="topbar"><div class="brand"><span class="brand-mark" aria-hidden="true">"A"</span><div><strong>"Auguri Cafe"</strong><span>"Inventory"</span></div></div></header>
                <section class="workspace">
                    <p class="notice" role="status">{move || notice.get()}</p>
                    <Show when=move || token.get().is_empty() fallback=move || view! {
                        <div class="workspace-heading"><div><h1>"Inventory workspace"</h1><p>{move || match role.get().as_str() {"owner" => "Owner", "manager" => "Manager", _ => "Staff"}}</p></div>
                        <button class="secondary" type="button" disabled=move || busy.get() on:click=move |_| {
                            token.set(String::new());
                            notice.set(String::new());
                        }>"Sign out"</button></div>
                        <nav class="workspace-nav" aria-label="Inventory sections">
                            {move || {
                                let account_role = role.get();
                                let mut tabs = vec![("actions","Stock Actions"),("stock","Inventory")];
                                if account_role == "staff" {
                                    tabs.push(("counts","My Counts"));
                                } else {
                                    tabs.extend([("catalog","Product Master"),("counts","Count Review"),("history","History"),("report","Reports")]);
                                    tabs.push(("team","Team Access"));
                                }
                                tabs.into_iter().map(|(id, label)| view! {
                                <button type="button" class:active=move || active_tab.get()==id
                                    aria-current=move || if active_tab.get()==id {"page"} else {"false"}
                                    on:click=move |_| active_tab.set(id)>{label}</button>
                            }).collect_view()}}
                        </nav>
                        <div class="metrics tab-metrics" hidden=move || active_tab.get()!="stock">
                            <div><span>"Products"</span><strong>{move || items.get().len()}</strong></div>
                            <div><span>"Delivery receipts"</span><strong>{move || deliveries.get().len()}</strong></div>
                            <div><span>"Pending counts"</span><strong>{move || counts.get().iter().filter(|row| row["approved_at"].is_null()).count()}</strong></div>
                        </div>
                        <div class="dashboard-grid">
                        <section class="panel" id="stock" hidden=move || active_tab.get()!="stock"><h2>"Current stock"</h2>{list_controls("Item, location, SKU, or unit",stock_query,stock_order)}
                        <p class="hint" role="status">{move || format!("{} matching stock rows",matching_stock.get().len())}</p>
                        <Show when=move || !stock_query.get().is_empty() && matching_stock.get().is_empty()><p class="empty">"No matching stock. Try a different term."</p></Show>
                        <Show when=move || stock.get().is_empty()><p class="empty">"No stock recorded yet. Receive stock to see it here."</p></Show>
                        <div class="table-wrap">
                        <table><thead><tr><th>"Item"</th><th>"Location"</th><th>"Quantity"</th></tr></thead>
                        <tbody>{move || matching_stock.get().into_iter().map(|row| view! {
                            <tr><td>{name(&items.get(), field(&row,"item_id"))}</td>
                                <td>{name(&locations.get(), field(&row,"location_id"))}</td>
                                <td>{format!("{} {}",row["quantity"],item_unit(&items.get(),field(&row,"item_id")))}</td></tr>
                        }).collect_view()}</tbody></table></div></section>
                        <Show when=move || role.get() != "staff">
                            <section class="panel catalog" id="new-item" hidden=move || active_tab.get()!="catalog" || !catalog_open.get()><h2>"Bagong item"</h2><p class="hint">"Idagdag muna sa catalog, pagkatapos ay i-restock."</p><Show when=move || catalog_open.get()>
                            <form on:submit=move |event: leptos::ev::SubmitEvent| {
                                event.prevent_default();
                                let threshold = reorder.get_untracked().parse::<f64>().unwrap_or(0.0);
                                let cost_text = item_cost.get_untracked();
                                let sale_text = sale.get_untracked();
                                let Some(cost_amount) = centavos(if cost_text.is_empty() { "0" } else { &cost_text }) else {
                                    notice.set("Enter a valid cost in pesos.".into()); return;
                                };
                                let sale_amount = centavos(&sale_text);
                                if !sale_text.is_empty() && sale_amount.is_none() {
                                    notice.set("Enter a valid price in pesos.".into()); return;
                                }
                                write("/rest/v1/items?select=id",json!({"name":new_item.get_untracked(),"base_unit":unit.get_untracked(),
                                    "category_id":category.get_untracked(),"default_location_id":default_location.get_untracked(),
                                    "drawer_number":drawer.get_untracked(),"reorder_level":threshold,"par_level":threshold,
                                    "cost_per_base_unit_centavos":cost_amount,"selling_price_centavos":sale_amount}));
                            }>
                                <label>"Name"<input required maxlength="120" on:input=move |e| new_item.set(event_target_value(&e))/></label>
                                <label>"Base unit"<select on:change=move |e| unit.set(event_target_value(&e))>
                                    <option>"pcs"</option><option>"g"</option><option>"kg"</option><option>"ml"</option><option>"l"</option>
                                </select></label>
                                <label>"Category"<select required on:change=move |e| category.set(event_target_value(&e))>
                                    <option value="">"Choose category"</option>
                                    {move || categories.get().into_iter().map(|row| view! {
                                        <option value=field(&row,"id").to_owned()>{field(&row,"name").to_owned()}</option>
                                    }).collect_view()}
                                </select></label>
                                <label>"Default location"<select required on:change=move |e| default_location.set(event_target_value(&e))>
                                    <option value="">"Choose location"</option>
                                    {move || locations.get().into_iter().map(|row| view! {
                                        <option value=field(&row,"id").to_owned()>{field(&row,"name").to_owned()}</option>
                                    }).collect_view()}
                                </select></label>
                                <label>"Cost per unit (₱)"<input type="number" min="0" step="0.01" on:input=move |e| item_cost.set(event_target_value(&e))/></label>
                                <label>"Price per unit (₱)"<input type="number" min="0" step="0.01" on:input=move |e| sale.set(event_target_value(&e))/></label>
                                <label>"Drawer number"<input maxlength="40" on:input=move |e| drawer.set(event_target_value(&e))/></label>
                                <label>"Reorder level"<input type="number" min="0" step="0.001" on:input=move |e| reorder.set(event_target_value(&e))/></label>
                                <button disabled=move || busy.get()>"Add item"</button>
                            </form></Show></section>
                        </Show>
                        <section class="panel action-panel" id="actions" hidden=move || active_tab.get()!="actions"><div class="action-heading"><h2>"Ano ang gagawin mo?"</h2><p class="hint">"Pumili ng action, item, at dami."</p></div>
                        <div class="quick-actions" aria-label="Common stock actions">
                            <button type="button" class:chosen=move || action.get()=="use" aria-pressed=move || (action.get()=="use").to_string()
                                on:click=move |_| { action.set("use".into()); more_actions.set(false); catalog_open.set(false); }><strong>"Nagamit"</strong><span>"Bawas sa stock"</span></button>
                            <button type="button" class:chosen=move || action.get()=="receive" aria-pressed=move || (action.get()=="receive").to_string()
                                on:click=move |_| { action.set("receive".into()); more_actions.set(false); catalog_open.set(false); }><strong>"Restock"</strong><span>"Dagdag sa stock"</span></button>
                            <Show when=move || role.get()!="staff">
                                <button type="button" class="new-product" on:click=move |_| { catalog_open.set(true); active_tab.set("catalog"); }><strong>"Bagong item"</strong><span>"Idagdag sa catalog"</span></button>
                            </Show>
                        </div>
<form class="stock-entry" aria-label="Review and save stock action" on:submit=submit>
                            <button type="button" class="secondary" aria-expanded=move || more_actions.get().to_string()
                                on:click=move |_| {
                                    if more_actions.get_untracked() {
                                        action.set("use".into());
                                        more_actions.set(false);
                                    } else {
                                        action.set("waste".into());
                                        more_actions.set(true);
                                    }
                                }>{move || if more_actions.get() {"Back to common actions"} else {"Ibang actions"}}</button>
                            <Show when=move || more_actions.get()>
                            <label>"Action"<select prop:value=move || action.get() on:change=move |e| action.set(event_target_value(&e))>
                                <option value="delivery">"Receive delivery"</option>
                                <option value="waste">"Waste"</option>
                                <option value="transfer">"Transfer"</option><option value="count">"Submit count"</option>
                            </select></label></Show>
                            {list_controls("Find an item by name, SKU, or unit",picker_query,picker_order)}
                            <p class="hint" role="status">{move || { let n = matching_items.get().len(); if n==0 {"No matching items. Try a different search.".into()} else {format!("{n} matching items")} }}</p>
                            <label>"Piliin ang item"<select required prop:value=move || item.get() on:change=move |e| {
                                let selected = event_target_value(&e);
                                let default = items.get_untracked().into_iter().find(|row| field(row,"id")==selected)
                                    .map(|row| field(&row,"default_location_id").to_owned()).unwrap_or_default();
                                item.set(selected);
                                location.set(default);
                            }>
                                <option value="">"Choose item"</option>
                                {move || {
                                    let all = items.get();
                                    let selected = item.get();
                                    let mut results = matching_items.get();
                                    if !selected.is_empty() && !results.iter().any(|row| field(row,"id")==selected) {
                                        if let Some(current) = all.into_iter().find(|row| field(row,"id")==selected) {
                                            results.insert(0,current);
                                        }
                                    }
                                    results
                                }.into_iter().map(|row| view! {
                                    <option value=field(&row,"id").to_owned()>{format!("{} ({})",field(&row,"name"),stock_unit(&row))}</option>
                                }).collect_view()}
                            </select></label>
                            <label>"Lokasyon"<select required prop:value=move || location.get() on:change=move |e| location.set(event_target_value(&e))>
                                <option value="">"Choose location"</option>
                                {move || locations.get().into_iter().map(|row| view! {
                                    <option value=field(&row,"id").to_owned()>{field(&row,"name").to_owned()}</option>
                                }).collect_view()}
                            </select></label>
                            <Show when=move || action.get()=="transfer">
                                <label>"Destination"<select required prop:value=move || destination.get() on:change=move |e| destination.set(event_target_value(&e))>
                                    <option value="">"Choose destination"</option>
                                    {move || locations.get().into_iter().map(|row| view! {
                                        <option value=field(&row,"id").to_owned()>{field(&row,"name").to_owned()}</option>
                                    }).collect_view()}
                                </select></label>
                            </Show>
                            <label><span>{move || { let unit = item_unit(&items.get(),&item.get()); if unit.is_empty() {"Dami".into()} else {format!("Dami ({unit})")} }}</span><input type="number" inputmode="decimal" min=move || if action.get()=="count" {"0"} else {"0.001"} step="0.001" required placeholder="0" prop:value=move || quantity.get() on:input=move |e| quantity.set(event_target_value(&e))/></label>
                            <Show when=move || action.get()=="delivery">
                                <label>"Supplier"<input required maxlength="120" prop:value=move || supplier.get() on:input=move |e| supplier.set(event_target_value(&e))/></label>
                                <label>"Invoice number"<input maxlength="120" prop:value=move || invoice.get() on:input=move |e| invoice.set(event_target_value(&e))/></label>
                                <label>"Expiry date"<input type="date" prop:value=move || expiry.get() on:input=move |e| expiry.set(event_target_value(&e))/></label>
                                <label>"Total cost (centavos)"<input type="number" min="0" step="1" required prop:value=move || cost.get() on:input=move |e| cost.set(event_target_value(&e))/></label>
                            </Show>
                            <button class="save-stock" disabled=move || busy.get()>{move || match action.get().as_str() {
                                "use" => "I-save ang nagamit", "receive" => "I-save ang restock", _ => "Save stock action"
                            }}</button>
                        </form>
                        </section></div><div class="history-grid" hidden=move || active_tab.get()!="history"><section class="panel" id="deliveries"><h2>"Deliveries and expiry dates"</h2>{list_controls("Product, supplier, or expiry date",delivery_query,delivery_order)}
                        <Show when=move || deliveries.get().is_empty()><p class="empty">"Delivery receipts will appear here."</p></Show>
                        <ul>{move || find_rows(deliveries.get(),&delivery_query.get(),&delivery_order.get(),|row| name(&items.get(),field(&row["stock_movements"],"item_id")),|row| format!("{} {}",field(row,"supplier_name"),field(row,"expires_on"))).into_iter().map(|row| view! {
                            <li>{format!("{} · {} · {}",name(&items.get(),field(&row["stock_movements"],"item_id")),
                                field(&row,"supplier_name"),row["expires_on"].as_str().unwrap_or("No expiry date"))}</li>
                        }).collect_view()}</ul>
                        </section></div><section class="panel workbook-panel" id="counts" hidden=move || active_tab.get()!="counts"><h2>{move || if role.get()=="staff" {"My stock counts"} else {"Review stock counts"}}</h2>{list_controls("Product, location, or count status",count_query,count_order)}
                        <Show when=move || counts.get().is_empty()><p class="empty">"Submitted counts will appear here."</p></Show>
                        <ul>{move || find_rows(counts.get(),&count_query.get(),&count_order.get(),|row| name(&items.get(),field(row,"item_id")),|row| format!("{} {}",name(&locations.get(),field(row,"location_id")),if row["approved_at"].is_null() {"pending"} else {"approved"})).into_iter().map(|row| {
                            let id = StoredValue::new(field(&row,"id").to_owned());
                            let pending=row["approved_at"].is_null();
                            view! { <li>
                                {format!("{} · {} · counted {} · {}",name(&items.get(),field(&row,"item_id")),
                                    name(&locations.get(),field(&row,"location_id")),row["counted"],
                                    if pending {"Pending"} else {"Approved"})}
                                <Show when=move || pending && role.get()!="staff">
                                    <button disabled=move || busy.get() on:click=move |_| write("/rest/v1/rpc/approve_stock_count",json!({"p_id":id.get_value()}))>"Approve"</button>
                                </Show>
                            </li> }
                        }).collect_view()}</ul>
                        </section>
                        <section class="panel workbook-panel" id="product-master" hidden=move || active_tab.get()!="catalog">
                            <div class="section-heading"><h2>"Product Master"</h2><Show when=move || role.get()!="staff" && !catalog_open.get()><button type="button" on:click=move |_| catalog_open.set(true)>"Bagong item"</button></Show></div>{list_controls("Product, drawer, or unit",catalog_query,catalog_order)}<p class="hint">"Unit cost, selling price, drawer, and reorder level."</p>
                            <div class="table-wrap"><table class="workbook-table">
                            <thead><tr><th>"Product"</th><th>"Unit"</th><th>"Cost per unit"</th><th>"Price per unit"</th><th>"Drawer"</th><th>"Reorder level"</th></tr></thead>
                            <tbody>{move || find_rows(items.get(),&catalog_query.get(),&catalog_order.get(),|row| field(row,"name").to_owned(),item_terms).into_iter().map(|row| view! {
                                <tr><td>{field(&row,"name").to_owned()}</td><td>{stock_unit(&row).to_owned()}</td>
                                    <td>{pesos(&row["cost_per_base_unit_centavos"])}</td><td>{pesos(&row["selling_price_centavos"])}</td>
                                    <td>{row["drawer_number"].as_str().filter(|s| !s.is_empty()).unwrap_or("—").to_owned()}</td>
                                    <td>{row["reorder_level"].to_string()}</td></tr>
                            }).collect_view()}</tbody></table></div>
                        </section>
                        <section class="panel workbook-panel" id="movement-log" hidden=move || active_tab.get()!="history">
                            <h2>"Stock In–Out history"</h2>{list_controls("Product, location, movement, or date",history_query,history_order)}
                            <p class="hint">"Latest 100 ledger entries. Quantities are shown in each item’s base unit."</p>
                            <button type="button" class="secondary" on:click=load_movements disabled=move || busy.get()>"Load recent movements"</button>
                            <div class="table-wrap"><table class="workbook-table">
                            <thead><tr><th>"Date and time (UTC)"</th><th>"Product"</th><th>"Location"</th><th>"Movement"</th><th>"Quantity"</th></tr></thead>
                            <tbody>{move || find_rows(movements.get(),&history_query.get(),&history_order.get(),|row| name(&items.get(),field(row,"item_id")),|row| format!("{} {} {}",name(&locations.get(),field(row,"location_id")),field(row,"kind"),field(row,"created_at"))).into_iter().map(|row| view! {
                                <tr><td>{field(&row,"created_at").to_owned()}</td><td>{name(&items.get(),field(&row,"item_id"))}</td>
                                    <td>{name(&locations.get(),field(&row,"location_id"))}</td>
                                    <td>{field(&row,"kind").replace('_'," ")}</td><td>{row["quantity"].to_string()}</td></tr>
                            }).collect_view()}</tbody></table></div>
                        </section>
                        <section class="panel workbook-panel" id="report" hidden=move || active_tab.get()!="report">
                            <h2>"Inventory report"</h2>{list_controls("Product, drawer, or unit",report_query,report_order)}
                            <p class="hint">"Date filters use Manila time. Stock cost and value use current unit prices. Leave dates blank for all recorded movements."</p>
                            <form class="report-filters" on:submit=run_report>
                                <label>"From"<input type="date" prop:value=move || from.get() on:input=move |e| from.set(event_target_value(&e))/></label>
                                <label>"Through"<input type="date" prop:value=move || through.get() on:input=move |e| through.set(event_target_value(&e))/></label>
                                <button disabled=move || busy.get()>"Run report"</button>
                            </form>
                            <div class="metrics report-metrics">
                                <div><span>"Needs reorder"</span><strong>{move || report.get().iter().filter(|row| row["reorder_required"] == true).count()}</strong></div>
                                <div><span>"Out of stock"</span><strong>{move || report.get().iter().filter(|row| row["closing"].as_f64().is_some_and(|q| q <= 0.0)).count()}</strong></div>
                                <div><span>"Total stock cost"</span><strong>{move || pesos(&json!(report.get().iter().filter_map(|row| row["cost_centavos"].as_i64()).fold(0_i64,i64::saturating_add)))}</strong></div>
                            </div>
                            <div class="table-wrap"><table class="workbook-table">
                            <thead><tr><th>"Product"</th><th>"Unit"</th><th>"Opening"</th><th>"In"</th><th>"Out"</th><th>"Count adjustment"</th>
                                <th>"Closing"</th><th>"Stock value"</th><th>"Stock cost"</th><th>"Reorder level"</th><th>"Reorder required"</th><th>"Drawer"</th></tr></thead>
                            <tbody>{move || find_rows(report.get(),&report_query.get(),&report_order.get(),|row| field(row,"product_name").to_owned(),|row| format!("{} {}",field(row,"drawer_number"),field(row,"base_unit"))).into_iter().map(|row| view! {
                                <tr><td>{field(&row,"product_name").to_owned()}</td><td>{item_unit(&items.get(),field(&row,"item_id"))}</td>
                                    <td>{row["opening"].to_string()}</td><td>{row["stock_in"].to_string()}</td><td>{row["stock_out"].to_string()}</td>
                                    <td>{row["adjustments"].to_string()}</td><td>{row["closing"].to_string()}</td>
                                    <td>{pesos(&row["value_centavos"])}</td><td>{pesos(&row["cost_centavos"])}</td>
                                    <td>{row["reorder_level"].to_string()}</td><td>{if row["reorder_required"] == true {"Yes"} else {"No"}}</td>
                                    <td>{row["drawer_number"].as_str().filter(|s| !s.is_empty()).unwrap_or("—").to_owned()}</td></tr>
                            }).collect_view()}</tbody></table></div>
                        </section>
                        <Show when=move || role.get()!="staff" && active_tab.get()=="team">
                            <section class="panel workbook-panel" id="team">
                                <h2>"Team Access"</h2>{list_controls("Name, role, or access status",team_query,team_order)}<p class="hint">"Enable or pause manager and staff accounts."</p>
                                <div class="table-wrap"><table><thead><tr><th>"Name"</th><th>"Role"</th><th>"Access"</th><th>"Action"</th></tr></thead>
                                <tbody>{move || find_rows(team.get(),&team_query.get(),&team_order.get(),|row| field(row,"full_name").to_owned(),|row| format!("{} {}",field(row,"role"),if row["active"]==true {"active"} else {"paused"})).into_iter().map(|member| {
                                    let id = StoredValue::new(field(&member,"id").to_owned());
                                    let enabled = member["active"]==true;
                                    let manageable = field(&member,"role")!="owner" && field(&member,"id")!=current_profile.get();
                                    view! {
                                        <tr><td>{field(&member,"full_name").to_owned()}</td><td>{field(&member,"role").to_owned()}</td>
                                            <td>{if enabled {"Active"} else {"Paused"}}</td>
                                            <td><Show when=move || manageable>
                                                <button type="button" class="secondary" disabled=move || busy.get()
                                                    on:click=move |_| update_access(id.get_value(), !enabled)>
                                                    {if enabled {"Pause access"} else {"Enable access"}}
                                                </button>
                                            </Show></td>
                                        </tr>
                                    }
                                }).collect_view()}</tbody></table></div>
                            </section>
                        </Show>
                    }>
                        <div class="login-layout"><div class="login-intro"><h1>"Keep your cafe in stock."</h1><p>"Check what’s on hand, receive deliveries, and record stock changes in one place."</p></div><div class="login-card"><h2>"Sign in"</h2><p class="hint">"Use your Auguri Inventory account."</p>
                        <form on:submit=login>
                            <label>"Email"<input type="email" autocomplete="username" required on:input=move |e| email.set(event_target_value(&e))/></label>
                            <label>"Password"<input type="password" autocomplete="current-password" required prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e))/></label>
                            <button disabled=move || busy.get()>"Sign in"</button>
                        </form></div></div>
                    </Show>
                </section>
            </main>
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    leptos::mount::mount_to_body(web::App);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
