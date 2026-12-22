use code_museum_domain::{
    parse_github_url, render_safe_markdown_html, PedestalType, RoomKind, SortOrder,
};
use code_museum_shared::{
    CreateCollectionRequest, ExhibitDto, ImportProjectRequest, MuseumOverviewResponse,
    UpdateExhibitRequest, UpdateMuseumRequest,
};
use js_sys::Reflect;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{CustomEvent, KeyboardEvent};

use crate::api;
use crate::bridge;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Museum3D,
    Gallery2D,
}

#[component]
pub fn App() -> impl IntoView {
    let overview = RwSignal::new(Option::<MuseumOverviewResponse>::None);
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(Option::<String>::None);

    let view_mode = RwSignal::new(ViewMode::Museum3D);
    let webgl_supported = RwSignal::new(true);
    let active_room = RwSignal::new("main-hall".to_string());
    let selected_exhibit_id = RwSignal::new(bridge::read_initial_exhibit_from_url());
    let quality = RwSignal::new("medium".to_string());
    let first_person = RwSignal::new(false);

    // Search, filters, and sort (shared between 3D and 2D views)
    let search_query = RwSignal::new(String::new());
    let filter_language = RwSignal::new(String::new());
    let filter_tech = RwSignal::new(String::new());
    let filter_collection = RwSignal::new(String::new());
    let sort_order = RwSignal::new("stars".to_string());

    // Modals
    let show_import_modal = RwSignal::new(false);
    let show_editor_modal = RwSignal::new(false);
    let toast_message = RwSignal::new(Option::<String>::None);

    // Load museum overview on mount
    let reload_museum = move || {
        loading.set(true);
        load_error.set(None);
        spawn_local(async move {
            match api::fetch_museum_overview("default").await {
                Ok(data) => {
                    overview.set(Some(data));
                    loading.set(false);
                }
                Err(err) => {
                    load_error.set(Some(err));
                    loading.set(false);
                }
            }
        });
    };

    Effect::new(move |_| {
        reload_museum();
    });

    // Listen to 3D canvas exhibit selection events dispatched from Three.js
    Effect::new(move |_| {
        if let Some(window) = web_sys::window() {
            let closure = Closure::<dyn FnMut(CustomEvent)>::new(move |ev: CustomEvent| {
                let detail = ev.detail();
                if let Ok(id_val) =
                    Reflect::get(&detail, &wasm_bindgen::JsValue::from_str("exhibitId"))
                {
                    if let Some(id) = id_val.as_string() {
                        selected_exhibit_id.set(Some(id.clone()));
                        bridge::update_browser_url(&format!("/exhibit/{id}"));
                    }
                }
            });
            let _ = window.add_event_listener_with_callback(
                "code-museum:select-exhibit",
                closure.as_ref().unchecked_ref(),
            );
            closure.forget();

            let esc_closure = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
                if ev.key() == "Escape" {
                    if show_import_modal.get_untracked() {
                        show_import_modal.set(false);
                    } else if show_editor_modal.get_untracked() {
                        show_editor_modal.set(false);
                    } else if selected_exhibit_id.get_untracked().is_some() {
                        selected_exhibit_id.set(None);
                        bridge::update_browser_url("/");
                        if view_mode.get_untracked() == ViewMode::Museum3D {
                            bridge::call_bridge_void("resetCamera");
                        }
                    }
                }
            });
            let _ = window
                .add_event_listener_with_callback("keydown", esc_closure.as_ref().unchecked_ref());
            esc_closure.forget();
        }
    });

    // Filtered exhibits across all rooms
    let filtered_exhibits = Memo::new(move |_| {
        let Some(data) = overview.get() else {
            return Vec::<ExhibitDto>::new();
        };
        let q = search_query.get().trim().to_ascii_lowercase();
        let lang = filter_language.get().trim().to_ascii_lowercase();
        let tech = filter_tech.get().trim().to_ascii_lowercase();
        let col = filter_collection.get();
        let sort = SortOrder::parse(&sort_order.get());

        let mut list: Vec<ExhibitDto> = data
            .exhibits
            .into_iter()
            .filter(|ex| {
                let p = &ex.project;
                let matches_q = q.is_empty()
                    || p.name.to_ascii_lowercase().contains(&q)
                    || p.owner.to_ascii_lowercase().contains(&q)
                    || p.description
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&q)
                    || p.primary_language
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&q)
                    || p.technologies
                        .iter()
                        .any(|t| t.name.to_ascii_lowercase().contains(&q) || t.slug.contains(&q));

                let matches_lang = lang.is_empty()
                    || p.primary_language
                        .as_deref()
                        .map(|l| l.to_ascii_lowercase() == lang)
                        .unwrap_or(false);

                let matches_tech = tech.is_empty()
                    || p.technologies
                        .iter()
                        .any(|t| t.slug == tech || t.name.to_ascii_lowercase() == tech);

                let matches_col = col.is_empty() || p.collection_ids.iter().any(|c| c == &col);

                matches_q && matches_lang && matches_tech && matches_col
            })
            .collect();

        match sort {
            SortOrder::Recent => {
                list.sort_by(|a, b| b.project.last_synced_at.cmp(&a.project.last_synced_at))
            }
            SortOrder::Name => list.sort_by(|a, b| {
                a.project
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.project.name.to_ascii_lowercase())
            }),
            SortOrder::Stars => list.sort_by(|a, b| b.project.stars.cmp(&a.project.stars)),
            SortOrder::Language => list.sort_by(|a, b| {
                a.project
                    .primary_language
                    .as_deref()
                    .unwrap_or("zzz")
                    .cmp(b.project.primary_language.as_deref().unwrap_or("zzz"))
            }),
        }

        list
    });

    // Exhibits visible in the currently selected 3D room
    let room_exhibits = Memo::new(move |_| {
        let all = filtered_exhibits.get();
        let room = active_room.get();
        let has_active_filter = !search_query.get().trim().is_empty()
            || !filter_language.get().is_empty()
            || !filter_tech.get().is_empty()
            || !filter_collection.get().is_empty();

        if has_active_filter {
            return all;
        }

        match room.as_str() {
            "featured-collection" => all.into_iter().filter(|e| e.featured).collect(),
            "experimental-wing" => all
                .into_iter()
                .filter(|e| e.room == "experimental-wing")
                .collect(),
            _ => all.into_iter().filter(|e| e.room == room).collect(),
        }
    });

    // Mount / update Three.js scene whenever 3D mode, room, quality, or room exhibits change
    Effect::new(move |_| {
        if view_mode.get() != ViewMode::Museum3D {
            return;
        }
        let Some(data) = overview.get() else {
            return;
        };
        let exhibits = room_exhibits.get();
        let room = active_room.get();
        let qual = quality.get();
        let accent = data.museum.accent_color.clone();

        spawn_local(async move {
            match bridge::mount_or_update_scene(
                "museum-3d-canvas",
                &room,
                &qual,
                &accent,
                &exhibits,
            )
            .await
            {
                Ok(true) => webgl_supported.set(true),
                Ok(false) => {
                    webgl_supported.set(false);
                    view_mode.set(ViewMode::Gallery2D);
                }
                Err(_) => {
                    webgl_supported.set(false);
                }
            }
        });
    });

    let selected_exhibit = Memo::new(move |_| {
        let id = selected_exhibit_id.get()?;
        let data = overview.get()?;
        data.exhibits
            .into_iter()
            .find(|e| e.id == id || e.project.id == id)
    });

    let on_select_exhibit = move |id: String| {
        selected_exhibit_id.set(Some(id.clone()));
        bridge::update_browser_url(&format!("/exhibit/{id}"));
        if view_mode.get() == ViewMode::Museum3D {
            bridge::call_bridge_str("selectExhibit", &id);
        }
    };

    let on_close_plaque = move || {
        selected_exhibit_id.set(None);
        bridge::update_browser_url("/");
        if view_mode.get() == ViewMode::Museum3D {
            bridge::call_bridge_void("resetCamera");
        }
    };

    view! {
        <header class="site-header">
            <div class="header-inner">
                <button
                    class="brand-link"
                    aria-label="Code Museum Home"
                    on:click=move |_| {
                        selected_exhibit_id.set(None);
                        bridge::update_browser_url("/");
                    }
                >
                    <img
                        class="brand-logo"
                        src="/assets/brand/logo-horizontal-dark.svg"
                        alt="Code Museum — A Museum of Code"
                    />
                </button>

                <nav class="nav-actions" aria-label="Primary navigation">
                    <div class="segmented-toggle" role="tablist" aria-label="View mode">
                        <button
                            class=move || if view_mode.get() == ViewMode::Museum3D { "segmented-btn active" } else { "segmented-btn" }
                            role="tab"
                            aria-selected=move || (view_mode.get() == ViewMode::Museum3D).to_string()
                            on:click=move |_| view_mode.set(ViewMode::Museum3D)
                        >
                            "Museum 3D"
                        </button>
                        <button
                            class=move || if view_mode.get() == ViewMode::Gallery2D { "segmented-btn active" } else { "segmented-btn" }
                            role="tab"
                            aria-selected=move || (view_mode.get() == ViewMode::Gallery2D).to_string()
                            on:click=move |_| {
                                bridge::call_bridge_void("disposeMuseum");
                                view_mode.set(ViewMode::Gallery2D);
                            }
                        >
                            "Gallery 2D"
                        </button>
                    </div>

                    <button class="btn" on:click=move |_| show_editor_modal.set(true)>
                        "Curator Editor"
                    </button>

                    <button class="btn btn-primary" on:click=move |_| show_import_modal.set(true)>
                        "+ Import Repository"
                    </button>
                </nav>
            </div>
        </header>

        <main class="page-shell">
            {move || toast_message.get().map(|msg| view! {
                <div class="alert alert-success" role="status" style="margin-bottom:1rem;display:flex;justify-content:space-between;align-items:center;">
                    <span>{msg}</span>
                    <button class="btn btn-sm btn-ghost" on:click=move |_| toast_message.set(None)>"Dismiss"</button>
                </div>
            })}

            // Hero Header
            <section class="hero-section">
                <div>
                    <p class="hero-eyebrow">"A MUSEUM OF CODE · RUST + WEBASSEMBLY + CLOUDFLARE"</p>
                    <h1 class="hero-title">
                        {move || overview.get().map(|o| o.museum.name).unwrap_or_else(|| "Code Museum".to_string())}
                    </h1>
                    <p class="hero-subtitle">
                        "Your code, curated. Explore GitHub repositories as interactive architectural exhibitions."
                    </p>
                    <div class="hero-cta-row">
                        <button
                            class="btn btn-primary"
                            on:click=move |_| {
                                view_mode.set(ViewMode::Museum3D);
                                active_room.set("main-hall".into());
                                bridge::call_bridge_void("resetCamera");
                            }
                        >
                            "Explore Museum"
                        </button>
                        <button class="btn" on:click=move |_| show_import_modal.set(true)>
                            "Import Repository"
                        </button>
                    </div>
                </div>

                <div class="hero-stats" aria-label="Museum collection statistics">
                    <div class="stat-cell">
                        <span class="stat-value">
                            {move || overview.get().map(|o| o.exhibits.len().to_string()).unwrap_or_else(|| "—".into())}
                        </span>
                        <span class="stat-label">"Exhibits"</span>
                    </div>
                    <div class="stat-cell">
                        <span class="stat-value">
                            {move || overview.get().map(|o| o.collections.len().to_string()).unwrap_or_else(|| "—".into())}
                        </span>
                        <span class="stat-label">"Collections"</span>
                    </div>
                    <div class="stat-cell">
                        <span class="stat-value">
                            {move || overview.get().map(|o| {
                                let mut langs: Vec<String> = o.exhibits.iter()
                                    .filter_map(|e| e.project.primary_language.clone())
                                    .collect();
                                langs.sort();
                                langs.dedup();
                                langs.len().to_string()
                            }).unwrap_or_else(|| "—".into())}
                        </span>
                        <span class="stat-label">"Languages"</span>
                    </div>
                </div>
            </section>

            // Loading / Error States
            {move || load_error.get().map(|err| view! {
                <div class="alert alert-error" role="alert" style="margin-bottom:1.25rem;">
                    <strong>"Unable to load museum data: "</strong> {err}
                    <button class="btn btn-sm" style="margin-left:0.75rem;" on:click=move |_| reload_museum()>
                        "Retry"
                    </button>
                </div>
            })}

            // Rooms + Search Toolbar
            <section class="toolbar-stack" aria-label="Gallery rooms and search">
                <div class="room-tabs" role="tablist" aria-label="Museum wings">
                    {RoomKind::all().iter().map(|&room_kind| {
                        let slug = room_kind.as_str().to_string();
                        let slug_click = slug.clone();
                        let slug_active = slug.clone();
                        let slug_count = slug.clone();
                        let label = room_kind.label();
                        view! {
                            <button
                                class=move || if active_room.get() == slug_active { "room-tab active" } else { "room-tab" }
                                role="tab"
                                on:click=move |_| {
                                    active_room.set(slug_click.clone());
                                    first_person.set(false);
                                }
                            >
                                <span>{label}</span>
                                <span class="room-count">
                                    {move || {
                                        let Some(o) = overview.get() else { return "0".to_string(); };
                                        let count = match slug_count.as_str() {
                                            "featured-collection" => o.exhibits.iter().filter(|e| e.featured).count(),
                                            other => o.exhibits.iter().filter(|e| e.room == other).count(),
                                        };
                                        count.to_string()
                                    }}
                                </span>
                            </button>
                        }
                    }).collect_view()}
                </div>

                <div class="search-bar">
                    <label class="sr-only" for="museum-search">"Search exhibits"</label>
                    <input
                        id="museum-search"
                        class="input search-input"
                        type="search"
                        placeholder="Search by repository, language, technology, or description…"
                        prop:value=move || search_query.get()
                        on:input=move |ev| search_query.set(event_target_value(&ev))
                    />

                    <select
                        class="select"
                        aria-label="Filter by language"
                        prop:value=move || filter_language.get()
                        on:change=move |ev| filter_language.set(event_target_value(&ev))
                    >
                        <option value="">"All Languages"</option>
                        {move || {
                            let Some(o) = overview.get() else { return Vec::new(); };
                            let mut langs: Vec<String> = o.exhibits.iter()
                                .filter_map(|e| e.project.primary_language.clone())
                                .collect();
                            langs.sort();
                            langs.dedup();
                            langs.into_iter().map(|l| {
                                let l2 = l.clone();
                                view! { <option value=l>{l2}</option> }
                            }).collect::<Vec<_>>()
                        }}
                    </select>

                    <select
                        class="select"
                        aria-label="Filter by collection"
                        prop:value=move || filter_collection.get()
                        on:change=move |ev| filter_collection.set(event_target_value(&ev))
                    >
                        <option value="">"All Collections"</option>
                        {move || {
                            let Some(o) = overview.get() else { return Vec::new(); };
                            o.collections.into_iter().map(|c| {
                                view! { <option value=c.id>{c.name}</option> }
                            }).collect::<Vec<_>>()
                        }}
                    </select>

                    <select
                        class="select"
                        aria-label="Sort exhibits"
                        prop:value=move || sort_order.get()
                        on:change=move |ev| sort_order.set(event_target_value(&ev))
                    >
                        <option value="stars">"Sort: Stars"</option>
                        <option value="recent">"Sort: Recently Synced"</option>
                        <option value="name">"Sort: Name"</option>
                        <option value="language">"Sort: Language"</option>
                    </select>

                    {move || {
                        let dirty = !search_query.get().is_empty()
                            || !filter_language.get().is_empty()
                            || !filter_tech.get().is_empty()
                            || !filter_collection.get().is_empty();
                        dirty.then(|| view! {
                            <button
                                class="btn btn-sm"
                                on:click=move |_| {
                                    search_query.set(String::new());
                                    filter_language.set(String::new());
                                    filter_tech.set(String::new());
                                    filter_collection.set(String::new());
                                }
                            >
                                "Clear Filters"
                            </button>
                        })
                    }}
                </div>
            </section>

            // Main Stage: Interactive 3D Museum OR 2D Accessible Gallery
            {move || match view_mode.get() {
                ViewMode::Museum3D => view! {
                    <section aria-label="Interactive 3D Code Museum">
                        <div class="museum-stage">
                            <div id="museum-3d-canvas" class="museum-canvas-host" role="application" aria-label="3D Museum Gallery Canvas"></div>

                            <div class="stage-hud-top">
                                <div class="hud-pill">
                                    <span style="color:var(--gold);font-family:var(--font-mono);font-weight:600;">
                                        {move || RoomKind::parse(&active_room.get()).map(|r| r.label()).unwrap_or("Main Hall")}
                                    </span>
                                    <span style="color:var(--text-secondary);">
                                        {move || format!("{} exhibits in view", room_exhibits.get().len())}
                                    </span>
                                </div>

                                <div class="hud-pill">
                                    <label for="quality-select" style="color:var(--text-secondary);">"Quality"</label>
                                    <select
                                        id="quality-select"
                                        class="select"
                                        style="padding:0.2rem 0.45rem;font-size:0.78rem;"
                                        prop:value=move || quality.get()
                                        on:change=move |ev| {
                                            let val = event_target_value(&ev);
                                            quality.set(val.clone());
                                            bridge::call_bridge_str("setQuality", &val);
                                        }
                                    >
                                        <option value="low">"Low"</option>
                                        <option value="medium">"Medium"</option>
                                        <option value="high">"High"</option>
                                    </select>
                                </div>
                            </div>

                            <div class="stage-hud-bottom">
                                <div class="hud-controls" role="group" aria-label="Camera controls">
                                    <button
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            first_person.set(false);
                                            bridge::call_bridge_str("setViewMode", "overview");
                                        }
                                    >
                                        "Overview"
                                    </button>
                                    <button
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            first_person.set(false);
                                            bridge::call_bridge_str("setViewMode", "exhibit");
                                        }
                                    >
                                        "Exhibit View"
                                    </button>
                                    <button
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            first_person.set(false);
                                            bridge::call_bridge_void("resetCamera");
                                        }
                                    >
                                        "Reset Camera"
                                    </button>
                                    <button
                                        class=move || if first_person.get() { "btn btn-sm btn-primary" } else { "btn btn-sm" }
                                        on:click=move |_| {
                                            let next = !first_person.get();
                                            first_person.set(next);
                                            bridge::call_bridge_bool("toggleFirstPerson", next);
                                        }
                                    >
                                        {move || if first_person.get() { "Exit Walk (WASD)" } else { "First-Person Walk" }}
                                    </button>
                                </div>

                                <div class="hud-pill" style="color:var(--text-secondary);">
                                    {move || if first_person.get() {
                                        "WASD / Arrows to walk · Drag to look"
                                    } else {
                                        "Drag to orbit · Scroll to zoom · Click a pedestal to inspect"
                                    }}
                                </div>
                            </div>
                        </div>

                        // Keyboard-accessible exhibit strip (allows full navigation without using WebGL canvas)
                        <div class="exhibit-strip" role="list" aria-label="Exhibits in current wing">
                            {move || {
                                let list = room_exhibits.get();
                                if list.is_empty() {
                                    return view! {
                                        <div class="alert alert-info" style="width:100%;">
                                            "No exhibits currently assigned to this wing. Switch wings or import a GitHub repository."
                                        </div>
                                    }.into_any();
                                }
                                list.into_iter().map(|ex| {
                                    let id = ex.id.clone();
                                    let id_sel = id.clone();
                                    let logo = ex.project.technologies.first()
                                        .map(|t| t.logo_path.clone())
                                        .unwrap_or_else(|| "/assets/logos/rust.svg".to_string());
                                    view! {
                                        <button
                                            class=move || if selected_exhibit_id.get().as_deref() == Some(id_sel.as_str()) {
                                                "exhibit-chip selected"
                                            } else {
                                                "exhibit-chip"
                                            }
                                            on:click=move |_| on_select_exhibit(id.clone())
                                        >
                                            <img class="tech-icon-sm" src=logo alt="" />
                                            <span>{ex.project.name}</span>
                                            <span style="color:var(--text-secondary);font-family:var(--font-mono);font-size:0.75rem;">
                                                {ex.project.primary_language.unwrap_or_else(|| "Code".into())}
                                            </span>
                                        </button>
                                    }
                                }).collect_view().into_any()
                            }}
                        </div>
                    </section>
                }.into_any(),

                ViewMode::Gallery2D => view! {
                    <section aria-label="2D Accessible Gallery Catalog">
                        {move || (!webgl_supported.get()).then(|| view! {
                            <div class="alert alert-info" style="margin-bottom:1rem;">
                                "WebGL is unavailable in this browser environment. Displaying the full 2D Gallery catalog."
                            </div>
                        })}

                        <div class="gallery-grid">
                            {move || {
                                let list = filtered_exhibits.get();
                                if loading.get() {
                                    return view! { <p style="color:var(--text-secondary);">"Loading museum catalog…"</p> }.into_any();
                                }
                                if list.is_empty() {
                                    return view! { <p style="color:var(--text-secondary);">"No exhibits match your current filters."</p> }.into_any();
                                }
                                list.into_iter().map(|ex| {
                                    let id = ex.id.clone();
                                    let p = ex.project;
                                    let primary_logo = p.technologies.first()
                                        .map(|t| t.logo_path.clone())
                                        .unwrap_or_else(|| "/assets/logos/rust.svg".to_string());
                                    view! {
                                        <article class="exhibit-card">
                                            <div class="card-header">
                                                <div>
                                                    <div class="card-owner">{p.owner}</div>
                                                    <h2 class="card-title">{p.name}</h2>
                                                </div>
                                                <img class="tech-icon-md" src=primary_logo alt="" />
                                            </div>

                                            <p class="card-desc">
                                                {p.description.unwrap_or_else(|| "No repository description provided.".into())}
                                            </p>

                                            <div class="badge-row">
                                                {p.primary_language.map(|lang| view! {
                                                    <span class="badge badge-gold">{lang}</span>
                                                })}
                                                {p.is_demo.then(|| view! {
                                                    <span class="badge badge-demo">"Demo Fixture"</span>
                                                })}
                                                {p.technologies.into_iter().take(4).map(|t| view! {
                                                    <span class="badge">
                                                        <img class="tech-icon-sm" style="width:14px;height:14px;padding:1px;" src=t.logo_path alt="" />
                                                        {t.name}
                                                    </span>
                                                }).collect_view()}
                                            </div>

                                            <div class="card-footer">
                                                <span>{format!("★ {} · Forks {}", format_count(p.stars), format_count(p.forks))}</span>
                                                <button class="btn btn-sm" on:click=move |_| on_select_exhibit(id.clone())>
                                                    "Inspect Plaque"
                                                </button>
                                            </div>
                                        </article>
                                    }
                                }).collect_view().into_any()
                            }}
                        </div>
                    </section>
                }.into_any(),
            }}

            // Curated Collections Section
            <section class="section-block" aria-label="Curated collections">
                <h2 class="section-heading">"Curated Collections"</h2>
                <p class="section-sub">"Filter the 3D museum or 2D gallery by thematic collection."</p>
                <div class="collection-grid">
                    {move || {
                        let Some(o) = overview.get() else { return Vec::new(); };
                        o.collections.into_iter().map(|c| {
                            let cid = c.id.clone();
                            let cid_active = cid.clone();
                            let count = c.project_ids.len();
                            view! {
                                <button
                                    class=move || if filter_collection.get() == cid_active { "collection-card active" } else { "collection-card" }
                                    on:click=move |_| {
                                        if filter_collection.get() == cid {
                                            filter_collection.set(String::new());
                                        } else {
                                            filter_collection.set(cid.clone());
                                        }
                                    }
                                >
                                    <div style="display:flex;justify-content:space-between;align-items:center;">
                                        <strong style="font-family:var(--font-serif);font-size:1.25rem;">{c.name}</strong>
                                        <span class="badge">{format!("{count} pieces")}</span>
                                    </div>
                                    <span style="color:var(--text-secondary);font-size:0.84rem;">{c.description}</span>
                                </button>
                            }
                        }).collect::<Vec<_>>()
                    }}
                </div>
            </section>

            // Official Technologies Wall
            <section class="section-block" aria-label="Technologies exhibited">
                <h2 class="section-heading">"Technologies Represented"</h2>
                <p class="section-sub">"Official language, framework, and toolchain marks available across museum pedestals."</p>
                <div class="tech-wall">
                    {move || {
                        let Some(o) = overview.get() else { return Vec::new(); };
                        o.technologies.into_iter().map(|t| {
                            let slug = t.slug.clone();
                            let slug_active = slug.clone();
                            view! {
                                <button
                                    class=move || if filter_tech.get() == slug_active { "tech-pill active" } else { "tech-pill" }
                                    on:click=move |_| {
                                        if filter_tech.get() == slug {
                                            filter_tech.set(String::new());
                                        } else {
                                            filter_tech.set(slug.clone());
                                        }
                                    }
                                >
                                    <img class="tech-icon-sm" src=t.logo_path alt=t.name.clone() />
                                    <span>{t.name}</span>
                                </button>
                            }
                        }).collect::<Vec<_>>()
                    }}
                </div>
            </section>
        </main>

        <footer class="site-footer">
            <span>"Code Museum — Built with Rust, Leptos, WebAssembly, Three.js, and Cloudflare Workers + D1."</span>
            <span>"Official technology marks belong to their respective owners (see docs/assets.md)."</span>
        </footer>

        // Exhibition Plaque Drawer
        {move || selected_exhibit.get().map(|exhibit| {
            let sync_loading = RwSignal::new(false);
            let sync_msg = RwSignal::new(Option::<String>::None);
            let project = exhibit.project.clone();
            let project_id = project.id.clone();
            let exhibit_id = exhibit.id.clone();
            let readme_html = project.readme.as_deref().map(render_safe_markdown_html);
            let repo_url = project.repository_url.clone();
            let homepage_url = project.homepage_url.clone();

            let total_lang_bytes: i64 = project.languages.values().copied().sum();
            let mut sorted_langs: Vec<(String, i64)> = project
                .languages
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            sorted_langs.sort_by(|a, b| b.1.cmp(&a.1));

            view! {
                <div
                    class="drawer-backdrop"
                    role="dialog"
                    aria-modal="true"
                    aria-label="Exhibit Plaque"
                    on:click=move |_| on_close_plaque()
                >
                    <aside class="plaque-drawer" on:click=move |ev| ev.stop_propagation()>
                        <div class="plaque-header">
                            <div>
                                <div class="card-owner">
                                    {format!("{} · {}", project.owner, RoomKind::parse(&exhibit.room).map(|r| r.label()).unwrap_or(&exhibit.room))}
                                </div>
                                <h2 class="plaque-title">{project.name.clone()}</h2>
                                {project.is_demo.then(|| view! {
                                    <span class="badge badge-demo" style="margin-top:0.35rem;">
                                        {project.demo_source_note.clone().unwrap_or_else(|| "Demonstration fixture".into())}
                                    </span>
                                })}
                            </div>
                            <button class="btn btn-sm" on:click=move |_| on_close_plaque()>
                                "Return to Room"
                            </button>
                        </div>

                        <p style="margin:0;color:var(--text-secondary);">
                            {project.description.clone().unwrap_or_else(|| "No description provided.".into())}
                        </p>

                        <div class="plaque-metrics">
                            <div class="metric-box">
                                <div class="k">"Stars"</div>
                                <div class="v">{format_count(project.stars)}</div>
                            </div>
                            <div class="metric-box">
                                <div class="k">"Forks"</div>
                                <div class="v">{format_count(project.forks)}</div>
                            </div>
                            <div class="metric-box">
                                <div class="k">"License"</div>
                                <div class="v" style="font-size:0.85rem;">
                                    {project.license.clone().unwrap_or_else(|| "Unspecified".into())}
                                </div>
                            </div>
                        </div>

                        <div class="badge-row">
                            {project.technologies.iter().map(|t| view! {
                                <span class="badge">
                                    <img class="tech-icon-sm" style="width:16px;height:16px;" src=t.logo_path.clone() alt="" />
                                    {t.name.clone()}
                                </span>
                            }).collect_view()}
                        </div>

                        {(!sorted_langs.is_empty() && total_lang_bytes > 0).then(|| {
                            let bar_items = sorted_langs.clone();
                            let legend_items = sorted_langs.clone();
                            view! {
                                <div class="lang-breakdown">
                                    <div class="lang-bar" aria-label="Language distribution">
                                        {bar_items.into_iter().take(5).enumerate().map(|(idx, (_name, val))| {
                                            let pct = (val as f64 / total_lang_bytes as f64) * 100.0;
                                            let colors = ["#C9A86A", "#568BFF", "#9567FF", "#65B891", "#DEA584"];
                                            let color = colors[idx % colors.len()];
                                            view! {
                                                <span style=format!("width:{pct:.1}%;background:{color};")></span>
                                            }
                                        }).collect_view()}
                                    </div>
                                    <div class="badge-row" style="margin-top:0.45rem;">
                                        {legend_items.into_iter().take(5).map(|(name, val)| {
                                            let pct = (val as f64 / total_lang_bytes as f64) * 100.0;
                                            view! {
                                                <span class="badge">{format!("{name} {pct:.0}%")}</span>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                            }
                        })}

                        {(!project.topics.is_empty()).then(|| view! {
                            <div class="badge-row">
                                {project.topics.iter().take(6).map(|topic| view! {
                                    <span class="badge badge-gold">{format!("#{topic}")}</span>
                                }).collect_view()}
                            </div>
                        })}

                        <div style="display:flex;flex-wrap:wrap;gap:0.5rem;">
                            <a class="btn btn-primary" href=repo_url target="_blank" rel="noopener noreferrer">
                                "Visit GitHub"
                            </a>
                            {homepage_url.map(|demo| view! {
                                <a class="btn" href=demo target="_blank" rel="noopener noreferrer">
                                    "Live Demo"
                                </a>
                            })}
                            <button
                                class="btn"
                                on:click=move |_| {
                                    bridge::copy_exhibit_share_link(&exhibit_id);
                                    sync_msg.set(Some("Exhibit link copied to clipboard.".into()));
                                }
                            >
                                "Copy Link"
                            </button>
                            <button
                                class="btn"
                                disabled=move || sync_loading.get()
                                on:click=move |_| {
                                    let pid = project_id.clone();
                                    sync_loading.set(true);
                                    sync_msg.set(None);
                                    spawn_local(async move {
                                        match api::sync_project_metadata(&pid).await {
                                            Ok(_) => {
                                                sync_msg.set(Some("Synced live metadata from GitHub.".into()));
                                                reload_museum();
                                            }
                                            Err(err) => sync_msg.set(Some(format!("Sync failed: {err}"))),
                                        }
                                        sync_loading.set(false);
                                    });
                                }
                            >
                                {move || if sync_loading.get() { "Syncing…" } else { "Sync GitHub" }}
                            </button>
                        </div>

                        {move || sync_msg.get().map(|m| view! {
                            <div class="alert alert-info">{m}</div>
                        })}

                        <div style="font-family:var(--font-mono);font-size:0.74rem;color:var(--text-secondary);">
                            {format!(
                                "Branch: {} · Last synced (UTC): {}",
                                project.default_branch.clone().unwrap_or_else(|| "main".into()),
                                project.last_synced_at
                            )}
                        </div>

                        {readme_html.map(|html| view! {
                            <div class="readme-box" inner_html=html></div>
                        })}
                    </aside>
                </div>
            }
        })}

        // Import Repository Modal
        {move || show_import_modal.get().then(|| {
            let repo_url = RwSignal::new(String::new());
            let room_choice = RwSignal::new(String::new());
            let pedestal_choice = RwSignal::new("obsidian".to_string());
            let submitting = RwSignal::new(false);
            let error_msg = RwSignal::new(Option::<String>::None);

            view! {
                <div
                    class="modal-backdrop"
                    role="dialog"
                    aria-modal="true"
                    aria-label="Import GitHub Repository"
                    on:click=move |_| show_import_modal.set(false)
                >
                    <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                        <div style="display:flex;justify-content:space-between;align-items:center;">
                            <h2 style="font-family:var(--font-serif);margin:0;font-size:1.75rem;">"Import GitHub Repository"</h2>
                            <button class="btn btn-sm btn-ghost" on:click=move |_| show_import_modal.set(false)>"Close"</button>
                        </div>
                        <p style="margin:0;color:var(--text-secondary);font-size:0.88rem;">
                            "Paste any public GitHub repository URL. Code Museum fetches live metadata, detects official technology logos, sanitizes the README, and places the exhibit in D1."
                        </p>

                        <div class="form-field">
                            <label class="form-label" for="import-url">"Repository URL"</label>
                            <input
                                id="import-url"
                                class="input"
                                type="url"
                                placeholder="https://github.com/owner/repository"
                                prop:value=move || repo_url.get()
                                on:input=move |ev| repo_url.set(event_target_value(&ev))
                            />
                        </div>

                        <div style="display:grid;grid-template-columns:1fr 1fr;gap:0.75rem;">
                            <div class="form-field">
                                <label class="form-label" for="import-room">"Gallery Wing"</label>
                                <select
                                    id="import-room"
                                    class="select"
                                    prop:value=move || room_choice.get()
                                    on:change=move |ev| room_choice.set(event_target_value(&ev))
                                >
                                    <option value="">"Auto-assign by technology"</option>
                                    <option value="main-hall">"Main Hall"</option>
                                    <option value="language-gallery">"Language Gallery"</option>
                                    <option value="framework-hall">"Framework Hall"</option>
                                    <option value="experimental-wing">"Experimental Wing"</option>
                                </select>
                            </div>

                            <div class="form-field">
                                <label class="form-label" for="import-pedestal">"Pedestal Style"</label>
                                <select
                                    id="import-pedestal"
                                    class="select"
                                    prop:value=move || pedestal_choice.get()
                                    on:change=move |ev| pedestal_choice.set(event_target_value(&ev))
                                >
                                    {PedestalType::all().iter().map(|&p| view! {
                                        <option value=p.as_str()>{p.label()}</option>
                                    }).collect_view()}
                                </select>
                            </div>
                        </div>

                        {move || error_msg.get().map(|err| view! {
                            <div class="alert alert-error">{err}</div>
                        })}

                        <div style="display:flex;justify-content:flex-end;gap:0.5rem;">
                            <button class="btn" on:click=move |_| show_import_modal.set(false)>"Cancel"</button>
                            <button
                                class="btn btn-primary"
                                disabled=move || submitting.get()
                                on:click=move |_| {
                                    let url_val = repo_url.get();
                                    if let Err(e) = parse_github_url(&url_val) {
                                        error_msg.set(Some(e.to_string()));
                                        return;
                                    }
                                    submitting.set(true);
                                    error_msg.set(None);
                                    let req = ImportProjectRequest {
                                        repository_url: url_val,
                                        room: (!room_choice.get().is_empty()).then(|| room_choice.get()),
                                        pedestal_type: Some(pedestal_choice.get()),
                                        collection_id: None,
                                    };
                                    spawn_local(async move {
                                        match api::import_github_repository(&req).await {
                                            Ok(resp) => {
                                                show_import_modal.set(false);
                                                active_room.set(resp.exhibit.room.clone());
                                                selected_exhibit_id.set(Some(resp.exhibit.id.clone()));
                                                toast_message.set(Some(format!(
                                                    "Exhibited {}/{} in {}.",
                                                    resp.project.owner, resp.project.name, resp.exhibit.room
                                                )));
                                                reload_museum();
                                            }
                                            Err(err) => error_msg.set(Some(err)),
                                        }
                                        submitting.set(false);
                                    });
                                }
                            >
                                {move || if submitting.get() { "Importing from GitHub…" } else { "Import & Exhibit" }}
                            </button>
                        </div>
                    </div>
                </div>
            }
        })}

        // Protected Curator Editor Modal
        {move || show_editor_modal.get().then(|| {
            let current = overview.get();
            let admin_enabled = current.as_ref().map(|o| o.museum.admin_editing_enabled).unwrap_or(false);
            let token_sig = RwSignal::new(String::new());
            let name_sig = RwSignal::new(current.as_ref().map(|o| o.museum.name.clone()).unwrap_or_else(|| "Code Museum".into()));
            let desc_sig = RwSignal::new(current.as_ref().map(|o| o.museum.description.clone()).unwrap_or_default());
            let accent_sig = RwSignal::new(current.as_ref().map(|o| o.museum.accent_color.clone()).unwrap_or_else(|| "#C9A86A".into()));
            let new_col_name = RwSignal::new(String::new());
            let first_ex = current.as_ref().and_then(|o| o.exhibits.first());
            let edit_exhibit_id = RwSignal::new(
                first_ex.map(|e| e.id.clone()).unwrap_or_default(),
            );
            let edit_room = RwSignal::new(
                first_ex.map(|e| e.room.clone()).unwrap_or_else(|| "main-hall".into()),
            );
            let edit_pedestal = RwSignal::new(
                first_ex.map(|e| e.pedestal_type.clone()).unwrap_or_else(|| "obsidian".into()),
            );
            let edit_featured = RwSignal::new(first_ex.map(|e| e.featured).unwrap_or(false));
            let status_msg = RwSignal::new(Option::<String>::None);

            view! {
                <div
                    class="modal-backdrop"
                    role="dialog"
                    aria-modal="true"
                    aria-label="Curator Museum Editor"
                    on:click=move |_| show_editor_modal.set(false)
                >
                    <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                        <div style="display:flex;justify-content:space-between;align-items:center;">
                            <h2 style="font-family:var(--font-serif);margin:0;font-size:1.75rem;">"Curator Editor"</h2>
                            <button class="btn btn-sm btn-ghost" on:click=move |_| show_editor_modal.set(false)>"Close"</button>
                        </div>

                        {if !admin_enabled {
                            view! {
                                <div class="alert alert-info">
                                    <strong>"Public editing is disabled."</strong>
                                    <p style="margin:0.4rem 0 0;">
                                        "To enable museum customization, set the Cloudflare Worker secret "
                                        <code>"MUSEUM_ADMIN_TOKEN"</code>
                                        " via "
                                        <code>"npx wrangler secret put MUSEUM_ADMIN_TOKEN"</code>
                                        " (see docs/deployment.md)."
                                    </p>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="form-field">
                                    <label class="form-label" for="admin-token">"Curator Bearer Token"</label>
                                    <input
                                        id="admin-token"
                                        class="input"
                                        type="password"
                                        placeholder="Enter MUSEUM_ADMIN_TOKEN"
                                        prop:value=move || token_sig.get()
                                        on:input=move |ev| token_sig.set(event_target_value(&ev))
                                    />
                                </div>

                                <div class="form-field">
                                    <label class="form-label" for="museum-name">"Museum Name"</label>
                                    <input
                                        id="museum-name"
                                        class="input"
                                        prop:value=move || name_sig.get()
                                        on:input=move |ev| name_sig.set(event_target_value(&ev))
                                    />
                                </div>

                                <div class="form-field">
                                    <label class="form-label" for="museum-desc">"Description"</label>
                                    <input
                                        id="museum-desc"
                                        class="input"
                                        prop:value=move || desc_sig.get()
                                        on:input=move |ev| desc_sig.set(event_target_value(&ev))
                                    />
                                </div>

                                <div class="form-field">
                                    <label class="form-label" for="museum-accent">"Gallery Accent Palette"</label>
                                    <select
                                        id="museum-accent"
                                        class="select"
                                        prop:value=move || accent_sig.get()
                                        on:change=move |ev| accent_sig.set(event_target_value(&ev))
                                    >
                                        <option value="#C9A86A">"Gallery Gold (#C9A86A)"</option>
                                        <option value="#568BFF">"Electric Blue (#568BFF)"</option>
                                        <option value="#9567FF">"Exhibition Violet (#9567FF)"</option>
                                        <option value="#65B891">"Emerald Accent (#65B891)"</option>
                                        <option value="#DEA584">"Rust Copper (#DEA584)"</option>
                                    </select>
                                </div>

                                <div style="display:flex;gap:0.5rem;">
                                    <button
                                        class="btn btn-primary"
                                        on:click=move |_| {
                                            let req = UpdateMuseumRequest {
                                                name: Some(name_sig.get()),
                                                description: Some(desc_sig.get()),
                                                theme: None,
                                                accent_color: Some(accent_sig.get()),
                                            };
                                            let tok = token_sig.get();
                                            spawn_local(async move {
                                                match api::update_museum_settings("default", &req, &tok).await {
                                                    Ok(_) => {
                                                        status_msg.set(Some("Museum settings saved.".into()));
                                                        reload_museum();
                                                    }
                                                    Err(e) => status_msg.set(Some(e)),
                                                }
                                            });
                                        }
                                    >
                                        "Save Museum Settings"
                                    </button>
                                </div>

                                <hr style="border:none;border-top:1px solid var(--border);margin:0.5rem 0;" />

                                <div class="form-field">
                                    <label class="form-label" for="edit-exhibit">"Customize Exhibit Pedestal & Wing"</label>
                                    <select
                                        id="edit-exhibit"
                                        class="select"
                                        prop:value=move || edit_exhibit_id.get()
                                        on:change=move |ev| {
                                            let next_id = event_target_value(&ev);
                                            edit_exhibit_id.set(next_id.clone());
                                            if let Some(ex) = overview
                                                .get_untracked()
                                                .and_then(|o| o.exhibits.into_iter().find(|e| e.id == next_id))
                                            {
                                                edit_room.set(ex.room);
                                                edit_pedestal.set(ex.pedestal_type);
                                                edit_featured.set(ex.featured);
                                            }
                                        }
                                    >
                                        {move || overview.get().map(|o| {
                                            o.exhibits.into_iter().map(|ex| view! {
                                                <option value=ex.id>{format!("{} ({})", ex.project.name, ex.room)}</option>
                                            }).collect_view()
                                        })}
                                    </select>
                                    <div style="display:grid;grid-template-columns:1fr 1fr;gap:0.5rem;margin-top:0.4rem;">
                                        <select
                                            class="select"
                                            aria-label="Assign wing"
                                            prop:value=move || edit_room.get()
                                            on:change=move |ev| edit_room.set(event_target_value(&ev))
                                        >
                                            {RoomKind::all().iter().map(|&r| view! {
                                                <option value=r.as_str()>{r.label()}</option>
                                            }).collect_view()}
                                        </select>
                                        <select
                                            class="select"
                                            aria-label="Assign pedestal"
                                            prop:value=move || edit_pedestal.get()
                                            on:change=move |ev| edit_pedestal.set(event_target_value(&ev))
                                        >
                                            {PedestalType::all().iter().map(|&p| view! {
                                                <option value=p.as_str()>{p.label()}</option>
                                            }).collect_view()}
                                        </select>
                                    </div>
                                    <div style="display:flex;align-items:center;justify-content:space-between;margin-top:0.45rem;">
                                        <label style="display:inline-flex;align-items:center;gap:0.4rem;font-size:0.84rem;color:var(--text-secondary);">
                                            <input
                                                type="checkbox"
                                                prop:checked=move || edit_featured.get()
                                                on:change=move |ev| edit_featured.set(event_target_checked(&ev))
                                            />
                                            "Featured piece"
                                        </label>
                                        <button
                                            class="btn btn-sm"
                                            on:click=move |_| {
                                                let eid = edit_exhibit_id.get();
                                                let tok = token_sig.get();
                                                let req = UpdateExhibitRequest {
                                                    room: Some(edit_room.get()),
                                                    pedestal_type: Some(edit_pedestal.get()),
                                                    position: None,
                                                    featured: Some(edit_featured.get()),
                                                };
                                                spawn_local(async move {
                                                    match api::update_exhibit_settings(&eid, &req, &tok).await {
                                                        Ok(_) => {
                                                            status_msg.set(Some("Exhibit updated.".into()));
                                                            reload_museum();
                                                        }
                                                        Err(e) => status_msg.set(Some(e)),
                                                    }
                                                });
                                            }
                                        >
                                            "Update Exhibit"
                                        </button>
                                    </div>
                                </div>

                                <hr style="border:none;border-top:1px solid var(--border);margin:0.5rem 0;" />

                                <div class="form-field">
                                    <label class="form-label" for="new-col">"Create Collection"</label>
                                    <div style="display:flex;gap:0.5rem;">
                                        <input
                                            id="new-col"
                                            class="input"
                                            style="flex:1;"
                                            placeholder="e.g., Personal Favorites"
                                            prop:value=move || new_col_name.get()
                                            on:input=move |ev| new_col_name.set(event_target_value(&ev))
                                        />
                                        <button
                                            class="btn"
                                            on:click=move |_| {
                                                let req = CreateCollectionRequest {
                                                    name: new_col_name.get(),
                                                    description: Some("Curated gallery collection".into()),
                                                };
                                                let tok = token_sig.get();
                                                spawn_local(async move {
                                                    match api::create_collection(&req, &tok).await {
                                                        Ok(_) => {
                                                            new_col_name.set(String::new());
                                                            status_msg.set(Some("Collection created.".into()));
                                                            reload_museum();
                                                        }
                                                        Err(e) => status_msg.set(Some(e)),
                                                    }
                                                });
                                            }
                                        >
                                            "Add"
                                        </button>
                                    </div>
                                </div>

                                {move || status_msg.get().map(|m| view! {
                                    <div class="alert alert-info">{m}</div>
                                })}
                            }.into_any()
                        }}
                    </div>
                </div>
            }
        })}
    }
}

fn format_count(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
