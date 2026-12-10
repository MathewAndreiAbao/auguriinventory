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
        let catalog = rows(request("/rest/v1/items?select=id,name,base_unit,default_location_id,drawer_number,reorder_level,cost_per_base_unit_centavos,selling_price_centavos&archived_at=is.null&order=name", token, None).await?);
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

    fn unique_match<'a>(entries: &'a [Value], label: &str) -> Option<&'a Value> {
        let normalize = |value: &str| value.replace('/', " ").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let label = normalize(label);
        let mut found = entries.iter().filter(|row| normalize(field(row, "name")) == label);
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    fn draft_command(raw: &str, items: &[Value], locations: &[Value]) -> Result<[String; 6], String> {
        let clean = raw.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
        let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut words = clean.splitn(2, ' ');
        let verb = words.next().unwrap_or_default();
        let rest = words.next().ok_or("Sabihin ang action, dami, item, at lokasyon.")?;
        let verb = match verb {
            "receive" | "restock" | "nag-restock" | "nagrestock" | "tanggap" | "tumanggap" | "tinanggap" | "natanggap" | "dagdag" | "magdagdag" | "idagdag" => "receive",
            "use" | "gamit" | "gamitin" | "ginamit" | "gumamit" | "nagamit" | "bawas" | "ibawas" => "use",
            "waste" | "tapon" | "itapon" | "tinapon" | "naitapon" => "waste",
            "transfer" | "lipat" | "ilipat" | "inilipat" | "maglipat" | "nilipat" => "transfer",
            "count" | "bilang" | "bilangin" | "binilang" | "nabilang" => "count",
            "delivery" | "deliberi" => "delivery",
            _ => return Err("Gamitin ang tanggap, gamit, tapon, lipat, bilang, o delivery.".into()),
        };
        let rest = rest.strip_prefix("po ").unwrap_or(rest);
        let rest = rest.strip_prefix("ng ").or_else(|| rest.strip_prefix("ang ")).unwrap_or(rest);
        let rest = rest.strip_prefix("po ").unwrap_or(rest);
        let (spoken_amount, rest) = rest.split_once(' ').ok_or("Ilagay ang dami bago ang pangalan ng item.")?;
        let number_words: &[&[&str]] = &[
            &["zero", "sero", "wala"], &["one", "isa", "isang"], &["two", "dalawa", "dalawang"],
            &["three", "tatlo", "tatlong"], &["four", "apat"], &["five", "lima", "limang"],
            &["six", "anim"], &["seven", "pito", "pitong"], &["eight", "walo", "walong"],
            &["nine", "siyam"], &["ten", "sampu", "sampung"], &["eleven"], &["twelve"],
            &["thirteen"], &["fourteen"], &["fifteen"], &["sixteen"], &["seventeen"], &["eighteen"], &["nineteen"],
            &["twenty", "dalawampu", "dalawampung"],
        ];
        let amount = number_words.iter().position(|variants| variants.contains(&spoken_amount))
            .map_or_else(|| spoken_amount.to_owned(), |n| n.to_string());
        let valid = amount.split_once('.').map_or_else(
            || !amount.is_empty() && amount.bytes().all(|c| c.is_ascii_digit()),
            |(whole, fraction)| !whole.is_empty() && !fraction.is_empty() && fraction.len() <= 3
                && whole.bytes().chain(fraction.bytes()).all(|c| c.is_ascii_digit()),
        );
        if !valid || !amount.parse::<f64>().is_ok_and(|n| n < 1_000_000_000_000.0 && (n > 0.0 || verb == "count")) {
            return Err("Gumamit ng digit o simpleng bilang, gaya ng 5, lima, o 2.5. Sa count lang puwedeng zero.".into());
        }
        let (label, route) = if verb == "transfer" {
            rest.rsplit_once(" mula sa ").or_else(|| rest.rsplit_once(" from "))
        } else {
            rest.rsplit_once(" sa ").or_else(|| rest.rsplit_once(" at "))
        }.ok_or("Sabihin ang lokasyon. Para sa lipat, gamitin ang “mula sa Lokasyon papuntang Destinasyon”.")?;
        let (place, destination) = if verb == "transfer" {
            let (origin, target) = route.split_once(" papunta sa ")
                .or_else(|| route.split_once(" papuntang "))
                .or_else(|| route.split_once(" to "))
                .or_else(|| route.split_once(" sa "))
                .ok_or("Sabihin kung saan ililipat ang stock.")?;
            (origin, Some(target))
        } else {
            (route, None)
        };
        let label = label.strip_prefix("na ").or_else(|| label.strip_prefix("ng ")).unwrap_or(label);
        let selected_item = unique_match(items, label)
            .ok_or("Walang eksaktong item na tugma. Gamitin ang pangalan nito sa catalog at alisin ang unit.")?;
        let location_label = |name: &str| match name.trim() {
            "kusina" => "kitchen".to_owned(),
            "kape bar" | "café bar" => "cafe bar".to_owned(),
            other => other.to_owned(),
        };
        let selected_place = unique_match(locations, place).or_else(|| unique_match(locations, &location_label(place)))
            .ok_or("Walang eksaktong lokasyon na tugma. Tingnan ang pangalan sa listahan.")?;
        let selected_destination = destination.map(|target| unique_match(locations, target)
            .or_else(|| unique_match(locations, &location_label(target)))
            .ok_or("Walang eksaktong destinasyon na tugma.")).transpose()?;
        let place_id = field(selected_place, "id");
        let dest_id = selected_destination.map_or("", |row| field(row, "id"));
        if dest_id == place_id { return Err("Choose two different locations for a transfer.".into()); }
        Ok([verb.to_owned(), amount, field(selected_item, "id").to_owned(), place_id.to_owned(),
            dest_id.to_owned(), field(selected_item, "base_unit").to_owned()])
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
        let command = RwSignal::new(String::new());
        let command_result = RwSignal::new(String::new());
        let review_command = move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            match draft_command(&command.get_untracked(), &items.get_untracked(), &locations.get_untracked()) {
                Ok([verb, amount, item_id, location_id, destination_id, base_unit]) => {
                    let message = format!("Draft ready. Review the fields below. Quantity is in {base_unit}.");
                    more_actions.set(!matches!(verb.as_str(), "use" | "receive"));
                    action.set(verb);
                    quantity.set(amount);
                    item.set(item_id);
                    location.set(location_id);
                    destination.set(destination_id);
                    supplier.set(String::new());
                    invoice.set(String::new());
                    expiry.set(String::new());
                    cost.set(String::new());
                    command_result.set(message);
                }
                Err(error) => command_result.set(error),
            }
        };
        let stock_search = RwSignal::new(String::new());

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
                        <section class="panel" id="stock" hidden=move || active_tab.get()!="stock"><h2>"Current stock"</h2>
                        <label class="search">"Search stock"<input type="search" placeholder="Item or location" on:input=move |event| stock_search.set(event_target_value(&event))/></label>
                        <Show when=move || stock.get().is_empty()><p class="empty">"No stock recorded yet. Receive stock to see it here."</p></Show>
                        <div class="table-wrap">
                        <table><thead><tr><th>"Item"</th><th>"Location"</th><th>"Quantity"</th></tr></thead>
                        <tbody>{move || stock.get().into_iter().filter(|row| {
                            let query = stock_search.get().trim().to_lowercase();
                            name(&items.get(), field(row,"item_id")).to_lowercase().contains(&query)
                                || name(&locations.get(), field(row,"location_id")).to_lowercase().contains(&query)
                        }).map(|row| view! {
                            <tr><td>{name(&items.get(), field(&row,"item_id"))}</td>
                                <td>{name(&locations.get(), field(&row,"location_id"))}</td>
                                <td>{row["quantity"].to_string()}</td></tr>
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
                        <details class="command-details"><summary>"Mag-type o magsalita"</summary>
                        <form class="command-box" on:submit=review_command>
                            <label for="stock-command">"Type or say a command"</label>
                            <p id="command-help" class="hint">"Examples: receive 5 Milk at Kitchen · transfer 2 Cups from Dry Storage to Cafe/Bar. Tagalog: Gumamit ng dalawang Milk sa kusina. Use the item’s base unit."</p>
                            <input id="stock-command" aria-describedby="command-help" maxlength="240" required
                                placeholder="use 2 Milk at Kitchen" on:input=move |event| {
                                    command.set(event_target_value(&event));
                                    command_result.set(String::new());
                                }/>
                            <div class="command-controls">
                                <label>"Voice language"<select id="voice-language"><option value="fil-PH">"Filipino / Taglish"</option><option value="en-PH">"English"</option></select></label>
                                <button type="button" class="secondary" id="voice-command" aria-pressed="false">"Speak"</button>
                                <button disabled=move || busy.get()>"Review command"</button>
                            </div>
                            <p class="hint" id="voice-status" role="status"></p>
                            <p class="hint" role="status">{move || command_result.get()}</p>
                        </form>
                        </details><form class="stock-entry" aria-label="Review and save stock action" on:submit=submit>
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
                            <label>"Piliin ang item"<select required prop:value=move || item.get() on:change=move |e| {
                                let selected = event_target_value(&e);
                                let default = items.get_untracked().into_iter().find(|row| field(row,"id")==selected)
                                    .map(|row| field(&row,"default_location_id").to_owned()).unwrap_or_default();
                                item.set(selected);
                                location.set(default);
                            }>
                                <option value="">"Choose item"</option>
                                {move || items.get().into_iter().map(|row| view! {
                                    <option value=field(&row,"id").to_owned()>{format!("{} ({})",field(&row,"name"),field(&row,"base_unit"))}</option>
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
                            <label>"Dami"<input type="number" inputmode="decimal" min=move || if action.get()=="count" {"0"} else {"0.001"} step="0.001" required placeholder="0" prop:value=move || quantity.get() on:input=move |e| quantity.set(event_target_value(&e))/></label>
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
                        </section></div><div class="history-grid" hidden=move || active_tab.get()!="history"><section class="panel" id="deliveries"><h2>"Deliveries and expiry dates"</h2>
                        <Show when=move || deliveries.get().is_empty()><p class="empty">"Delivery receipts will appear here."</p></Show>
                        <ul>{move || deliveries.get().into_iter().map(|row| view! {
                            <li>{format!("{} · {} · {}",name(&items.get(),field(&row["stock_movements"],"item_id")),
                                field(&row,"supplier_name"),row["expires_on"].as_str().unwrap_or("No expiry date"))}</li>
                        }).collect_view()}</ul>
                        </section></div><section class="panel workbook-panel" id="counts" hidden=move || active_tab.get()!="counts"><h2>{move || if role.get()=="staff" {"My stock counts"} else {"Review stock counts"}}</h2>
                        <Show when=move || counts.get().is_empty()><p class="empty">"Submitted counts will appear here."</p></Show>
                        <ul>{move || counts.get().into_iter().map(|row| {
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
                            <div class="section-heading"><h2>"Product Master"</h2><Show when=move || role.get()!="staff" && !catalog_open.get()><button type="button" on:click=move |_| catalog_open.set(true)>"Bagong item"</button></Show></div><p class="hint">"Unit cost, selling price, drawer, and reorder level."</p>
                            <div class="table-wrap"><table class="workbook-table">
                            <thead><tr><th>"Product"</th><th>"Unit"</th><th>"Cost per unit"</th><th>"Price per unit"</th><th>"Drawer"</th><th>"Reorder level"</th></tr></thead>
                            <tbody>{move || items.get().into_iter().map(|row| view! {
                                <tr><td>{field(&row,"name").to_owned()}</td><td>{field(&row,"base_unit").to_owned()}</td>
                                    <td>{pesos(&row["cost_per_base_unit_centavos"])}</td><td>{pesos(&row["selling_price_centavos"])}</td>
                                    <td>{row["drawer_number"].as_str().filter(|s| !s.is_empty()).unwrap_or("—").to_owned()}</td>
                                    <td>{row["reorder_level"].to_string()}</td></tr>
                            }).collect_view()}</tbody></table></div>
                        </section>
                        <section class="panel workbook-panel" id="movement-log" hidden=move || active_tab.get()!="history">
                            <h2>"Stock In–Out history"</h2>
                            <p class="hint">"Latest 100 ledger entries. Quantities are shown in each item’s base unit."</p>
                            <button type="button" class="secondary" on:click=load_movements disabled=move || busy.get()>"Load recent movements"</button>
                            <div class="table-wrap"><table class="workbook-table">
                            <thead><tr><th>"Date and time (UTC)"</th><th>"Product"</th><th>"Location"</th><th>"Movement"</th><th>"Quantity"</th></tr></thead>
                            <tbody>{move || movements.get().into_iter().map(|row| view! {
                                <tr><td>{field(&row,"created_at").to_owned()}</td><td>{name(&items.get(),field(&row,"item_id"))}</td>
                                    <td>{name(&locations.get(),field(&row,"location_id"))}</td>
                                    <td>{field(&row,"kind").replace('_'," ")}</td><td>{row["quantity"].to_string()}</td></tr>
                            }).collect_view()}</tbody></table></div>
                        </section>
                        <section class="panel workbook-panel" id="report" hidden=move || active_tab.get()!="report">
                            <h2>"Inventory report"</h2>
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
                            <tbody>{move || report.get().into_iter().map(|row| view! {
                                <tr><td>{field(&row,"product_name").to_owned()}</td><td>{field(&row,"base_unit").to_owned()}</td>
                                    <td>{row["opening"].to_string()}</td><td>{row["stock_in"].to_string()}</td><td>{row["stock_out"].to_string()}</td>
                                    <td>{row["adjustments"].to_string()}</td><td>{row["closing"].to_string()}</td>
                                    <td>{pesos(&row["value_centavos"])}</td><td>{pesos(&row["cost_centavos"])}</td>
                                    <td>{row["reorder_level"].to_string()}</td><td>{if row["reorder_required"] == true {"Yes"} else {"No"}}</td>
                                    <td>{row["drawer_number"].as_str().filter(|s| !s.is_empty()).unwrap_or("—").to_owned()}</td></tr>
                            }).collect_view()}</tbody></table></div>
                        </section>
                        <Show when=move || role.get()!="staff" && active_tab.get()=="team">
                            <section class="panel workbook-panel" id="team">
                                <h2>"Team Access"</h2><p class="hint">"Enable or pause manager and staff accounts."</p>
                                <div class="table-wrap"><table><thead><tr><th>"Name"</th><th>"Role"</th><th>"Access"</th><th>"Action"</th></tr></thead>
                                <tbody>{move || team.get().into_iter().map(|member| {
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
