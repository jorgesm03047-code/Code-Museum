use code_museum_domain::{
    is_valid_github_owner, parse_github_url, render_safe_markdown_html, PedestalType, RoomKind,
    SortOrder,
};
use code_museum_shared::{
    CreateCollectionRequest, ExhibitDto, ImportProjectRequest, MuseumOverviewResponse,
    RepoFileContentResponse, RepoTreeResponse, UpdateExhibitRequest, UpdateMuseumRequest,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlaqueTab {
    Overview,
    Code,
    Commits,
}

#[component]
pub fn App() -> impl IntoView {
    let initial_profile = bridge::read_initial_profile_from_url();
    let active_museum_id = RwSignal::new(
        initial_profile
            .as_ref()
            .map(|u| format!("u-{}", u.to_ascii_lowercase()))
            .unwrap_or_else(|| "default".to_string()),
    );
    let profile_username_input = RwSignal::new(initial_profile.clone().unwrap_or_default());
    let generating_profile = RwSignal::new(false);

    let overview = RwSignal::new(Option::<MuseumOverviewResponse>::None);
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(Option::<String>::None);

    let view_mode = RwSignal::new(ViewMode::Museum3D);
    let webgl_supported = RwSignal::new(true);
    let active_room = RwSignal::new("main-hall".to_string());
    let selected_exhibit_id = RwSignal::new(bridge::read_initial_exhibit_from_url());
    let quality = RwSignal::new("medium".to_string());
    let first_person = RwSignal::new(false);

    // Search & filters (shared between 3D and 2D views)
    let search_query = RwSignal::new(String::new());
    let filter_language = RwSignal::new(String::new());
    let filter_tech = RwSignal::new(String::new());
    let filter_collection = RwSignal::new(String::new());
    let sort_order = RwSignal::new("stars".to_string());

    // Modals & notifications
    let show_import_modal = RwSignal::new(false);
    let show_editor_modal = RwSignal::new(false);
    let toast_message = RwSignal::new(Option::<String>::None);

    let load_museum_by_id = move |museum_id: String| {
        loading.set(true);
        load_error.set(None);
        spawn_local(async move {
            match api::fetch_museum_overview(&museum_id).await {
                Ok(data) => {
                    overview.set(Some(data));
                    loading.set(false);
                }
                Err(err) => {
                    // If a /u/<username> museum hasn't been generated yet, generate it on the fly!
                    if let Some(uname) = museum_id.strip_prefix("u-") {
                        match api::import_github_profile(uname).await {
                            Ok(resp) => {
                                overview.set(Some(resp.overview));
                                loading.set(false);
                                toast_message.set(Some(format!(
                                    "Generated 3D museum for @{} ({} repos).",
                                    resp.username, resp.imported_count
                                )));
                                return;
                            }
                            Err(e) => {
                                load_error.set(Some(e));
                                loading.set(false);
                                return;
                            }
                        }
                    }
                    load_error.set(Some(err));
                    loading.set(false);
                }
            }
        });
    };

    let reload_museum = move || {
        load_museum_by_id(active_museum_id.get_untracked());
    };

    Effect::new(move |_| {
        reload_museum();
    });

    // Global 3D exhibit click + Escape key listener
    Effect::new(move |_| {
        if let Some(window) = web_sys::window() {
            let closure = Closure::<dyn FnMut(CustomEvent)>::new(move |ev: CustomEvent| {
                let detail = ev.detail();
                if let Ok(id_val) =
                    Reflect::get(&detail, &wasm_bindgen::JsValue::from_str("exhibitId"))
                {
                    if let Some(id) = id_val.as_string() {
                        selected_exhibit_id.set(Some(id.clone()));
                    }
                }
            });
            let _ = window.add_event_listener_with_callback(
                "code-museum:select-exhibit",
                closure.as_ref().unchecked_ref(),
            );
            closure.forget();

            let esc = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
                if ev.key() == "Escape" {
                    if show_import_modal.get_untracked() {
                        show_import_modal.set(false);
                    } else if show_editor_modal.get_untracked() {
                        show_editor_modal.set(false);
                    } else if selected_exhibit_id.get_untracked().is_some() {
                        selected_exhibit_id.set(None);
                        if view_mode.get_untracked() == ViewMode::Museum3D {
                            bridge::call_bridge_void("resetCamera");
                        }
                    }
                }
            });
            let _ =
                window.add_event_listener_with_callback("keydown", esc.as_ref().unchecked_ref());
            esc.forget();
        }
    });

    let trigger_profile_generation = move || {
        let raw = profile_username_input.get_untracked();
        let uname = raw.trim().trim_start_matches('@').to_string();
        if !is_valid_github_owner(&uname) {
            toast_message.set(Some(
                "Enter a valid GitHub username (e.g. rust-lang).".into(),
            ));
            return;
        }
        generating_profile.set(true);
        spawn_local(async move {
            match api::import_github_profile(&uname).await {
                Ok(resp) => {
                    active_museum_id.set(resp.museum_id.clone());
                    active_room.set("main-hall".into());
                    selected_exhibit_id.set(None);
                    overview.set(Some(resp.overview));
                    bridge::update_browser_url(&resp.share_path);
                    toast_message.set(Some(format!(
                        "Generated @{}'s 3D Museum ({} repositories). Share: {}",
                        resp.username, resp.imported_count, resp.share_path
                    )));
                }
                Err(err) => toast_message.set(Some(format!("Profile import failed: {err}"))),
            }
            generating_profile.set(false);
        });
    };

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

    let room_exhibits = Memo::new(move |_| {
        let all = filtered_exhibits.get();
        let room = active_room.get();
        let has_filter = !search_query.get().trim().is_empty()
            || !filter_language.get().is_empty()
            || !filter_tech.get().is_empty()
            || !filter_collection.get().is_empty();
        if has_filter {
            return all;
        }
        match room.as_str() {
            "featured-collection" => all.into_iter().filter(|e| e.featured).collect(),
            _ => all.into_iter().filter(|e| e.room == room).collect(),
        }
    });

    // Mount / update full-bleed Three.js scene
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
                Err(_) => webgl_supported.set(false),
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
        if view_mode.get() == ViewMode::Museum3D {
            bridge::call_bridge_str("selectExhibit", &id);
        }
    };

    let on_close_plaque = move || {
        selected_exhibit_id.set(None);
        if view_mode.get() == ViewMode::Museum3D {
            bridge::call_bridge_void("resetCamera");
        }
    };

    view! {
        // Floating Top Command Bar
        <header class="top-bar">
            <div class="top-left">
                <button
                    class="brand-btn"
                    on:click=move |_| {
                        active_museum_id.set("default".into());
                        active_room.set("main-hall".into());
                        selected_exhibit_id.set(None);
                        bridge::update_browser_url("/");
                        load_museum_by_id("default".into());
                    }
                >
                    <img class="brand-emblem" src="/assets/brand/mark-dark.svg" alt="Code Museum" />
                    <div class="brand-meta">
                        <span class="brand-name">
                            {move || overview.get().map(|o| o.museum.name).unwrap_or_else(|| "CODE MUSEUM".into())}
                        </span>
                        <span class="brand-sub">"A MUSEUM OF CODE"</span>
                    </div>
                </button>
            </div>

            // Real Utility: 1-Click GitHub Profile -> 3D Portfolio Generator
            <form
                class="profile-generator"
                on:submit=move |ev| {
                    ev.prevent_default();
                    trigger_profile_generation();
                }
            >
                <span class="profile-at">"@"</span>
                <label class="sr-only" for="github-profile-input">"GitHub username"</label>
                <input
                    id="github-profile-input"
                    class="profile-input"
                    type="text"
                    placeholder="GitHub username → 3D Portfolio"
                    prop:value=move || profile_username_input.get()
                    on:input=move |ev| profile_username_input.set(event_target_value(&ev))
                />
                <button
                    class="btn btn-primary btn-pill"
                    type="submit"
                    disabled=move || generating_profile.get()
                >
                    {move || if generating_profile.get() { "Building…" } else { "Generate 3D" }}
                </button>
            </form>

            <nav class="top-right" aria-label="Primary actions">
                <div class="segmented-toggle" role="tablist" aria-label="View mode">
                    <button
                        class=move || if view_mode.get() == ViewMode::Museum3D { "segmented-btn active" } else { "segmented-btn" }
                        role="tab"
                        on:click=move |_| view_mode.set(ViewMode::Museum3D)
                    >
                        "3D Museum"
                    </button>
                    <button
                        class=move || if view_mode.get() == ViewMode::Gallery2D { "segmented-btn active" } else { "segmented-btn" }
                        role="tab"
                        on:click=move |_| {
                            bridge::call_bridge_void("disposeMuseum");
                            view_mode.set(ViewMode::Gallery2D);
                        }
                    >
                        "2D Catalog"
                    </button>
                </div>

                <button class="btn btn-sm" on:click=move |_| show_import_modal.set(true)>
                    "+ Repo"
                </button>
                <button class="btn btn-sm" on:click=move |_| show_editor_modal.set(true)>
                    "Curator"
                </button>
            </nav>
        </header>

        // Floating Toast
        {move || toast_message.get().map(|msg| view! {
            <div class="toast-float" role="status">
                <span>{msg}</span>
                <button class="btn btn-sm btn-ghost" on:click=move |_| toast_message.set(None)>"✕"</button>
            </div>
        })}

        // Main View: Full-Bleed 3D Museum OR Editorial 2D Catalog
        {move || match view_mode.get() {
            ViewMode::Museum3D => view! {
                <main class="immersive-stage">
                    <div id="museum-3d-canvas" class="museum-canvas-host" role="application" aria-label="3D Museum Gallery Canvas"></div>

                    // Floating Left Wing Rail
                    <aside class="hud-left-rail" aria-label="Museum wings">
                        {RoomKind::all().iter().map(|&room_kind| {
                            let slug = room_kind.as_str().to_string();
                            let slug_click = slug.clone();
                            let slug_active = slug.clone();
                            let slug_count = slug.clone();
                            let label = room_kind.label();
                            view! {
                                <button
                                    class=move || if active_room.get() == slug_active { "wing-pill active" } else { "wing-pill" }
                                    on:click=move |_| {
                                        active_room.set(slug_click.clone());
                                        first_person.set(false);
                                    }
                                >
                                    <span>{label}</span>
                                    <span class="wing-count">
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
                    </aside>

                    // Floating Top-Right Telemetry & Share Pill
                    <aside class="hud-top-right">
                        <div class="glass-card museum-badge-row">
                            <span style="color:var(--gold);font-family:var(--font-mono);">
                                {move || format!("{} exhibits", overview.get().map(|o| o.exhibits.len()).unwrap_or(0))}
                            </span>
                            <span style="color:var(--text-muted);">"·"</span>
                            <button
                                class="btn btn-sm btn-ghost"
                                style="padding:0.15rem 0.45rem;"
                                on:click=move |_| {
                                    let origin = bridge::current_origin();
                                    let mid = active_museum_id.get_untracked();
                                    let url = if let Some(u) = mid.strip_prefix("u-") {
                                        format!("{origin}/u/{u}")
                                    } else {
                                        origin
                                    };
                                    bridge::copy_text_to_clipboard(&url);
                                    toast_message.set(Some(format!("Copied museum URL: {url}")));
                                }
                            >
                                "Share Museum"
                            </button>
                        </div>
                        {move || load_error.get().map(|err| view! {
                            <div class="alert alert-error" style="max-width:300px;">{err}</div>
                        })}
                    </aside>

                    // Floating Bottom Exhibit Dock + Camera Controls
                    <div class="hud-bottom-dock">
                        <div class="exhibit-dock" role="list" aria-label="Exhibits in current wing">
                            {move || {
                                let list = room_exhibits.get();
                                if loading.get() {
                                    return view! { <span style="padding:0.4rem 0.8rem;color:var(--text-secondary);">"Loading gallery…"</span> }.into_any();
                                }
                                if list.is_empty() {
                                    return view! {
                                        <span style="padding:0.4rem 0.8rem;color:var(--text-secondary);">
                                            "No exhibits in this wing. Switch wings or enter a GitHub username above."
                                        </span>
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
                                                "dock-item selected"
                                            } else {
                                                "dock-item"
                                            }
                                            on:click=move |_| on_select_exhibit(id.clone())
                                        >
                                            <img class="tech-icon-sm" src=logo alt="" />
                                            <span>{ex.project.name}</span>
                                            <span style="color:var(--gold);font-family:var(--font-mono);font-size:0.7rem;">
                                                {format!("★{}", format_count(ex.project.stars))}
                                            </span>
                                        </button>
                                    }
                                }).collect_view().into_any()
                            }}
                        </div>

                        <div class="camera-dock" role="group" aria-label="Camera controls">
                            <button class="btn btn-sm btn-ghost" on:click=move |_| {
                                first_person.set(false);
                                bridge::call_bridge_str("setViewMode", "overview");
                            }>"Overview"</button>
                            <button class="btn btn-sm btn-ghost" on:click=move |_| {
                                first_person.set(false);
                                bridge::call_bridge_void("resetCamera");
                            }>"Reset"</button>
                            <button
                                class=move || if first_person.get() { "btn btn-sm btn-primary" } else { "btn btn-sm btn-ghost" }
                                on:click=move |_| {
                                    let next = !first_person.get();
                                    first_person.set(next);
                                    bridge::call_bridge_bool("toggleFirstPerson", next);
                                }
                            >
                                {move || if first_person.get() { "Exit Walk" } else { "Walk (WASD)" }}
                            </button>
                            <select
                                class="select"
                                aria-label="Graphics quality"
                                style="padding:0.22rem 0.45rem;font-size:0.74rem;"
                                prop:value=move || quality.get()
                                on:change=move |ev| {
                                    let val = event_target_value(&ev);
                                    quality.set(val.clone());
                                    bridge::call_bridge_str("setQuality", &val);
                                }
                            >
                                <option value="low">"Low"</option>
                                <option value="medium">"Med"</option>
                                <option value="high">"High"</option>
                            </select>
                        </div>
                    </div>
                </main>
            }.into_any(),

            ViewMode::Gallery2D => view! {
                <main class="catalog-shell">
                    {move || (!webgl_supported.get()).then(|| view! {
                        <div class="alert alert-info" style="margin-bottom:1rem;">
                            "WebGL is unavailable in this browser. Showing the accessible 2D Catalog."
                        </div>
                    })}

                    <div class="catalog-hero">
                        <div>
                            <div style="font-family:var(--font-mono);font-size:0.72rem;color:var(--gold);letter-spacing:0.12em;">
                                "ACCESSIBLE 2D CATALOG & CODE INSPECTOR"
                            </div>
                            <h1 class="catalog-title">
                                {move || overview.get().map(|o| o.museum.name).unwrap_or_else(|| "Code Museum".into())}
                            </h1>
                            <p style="margin:0;color:var(--text-secondary);max-width:60ch;">
                                {move || overview.get().map(|o| o.museum.description).unwrap_or_default()}
                            </p>
                        </div>
                        <button class="btn btn-primary" on:click=move |_| view_mode.set(ViewMode::Museum3D)>
                            "Enter 3D Museum"
                        </button>
                    </div>

                    <div class="search-bar">
                        <input
                            class="input"
                            style="flex:1 1 240px;"
                            type="search"
                            placeholder="Search repositories, languages, technologies…"
                            prop:value=move || search_query.get()
                            on:input=move |ev| search_query.set(event_target_value(&ev))
                        />
                        <select
                            class="select"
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
                            prop:value=move || sort_order.get()
                            on:change=move |ev| sort_order.set(event_target_value(&ev))
                        >
                            <option value="stars">"Sort: Stars"</option>
                            <option value="recent">"Sort: Recently Synced"</option>
                            <option value="name">"Sort: Name"</option>
                            <option value="language">"Sort: Language"</option>
                        </select>
                    </div>

                    <div class="gallery-grid">
                        {move || {
                            let list = filtered_exhibits.get();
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
                                            {p.primary_language.map(|lang| view! { <span class="badge badge-gold">{lang}</span> })}
                                            {p.is_demo.then(|| view! { <span class="badge badge-demo">"Demo Fixture"</span> })}
                                            {p.technologies.into_iter().take(4).map(|t| view! {
                                                <span class="badge">
                                                    <img class="tech-icon-sm" style="width:14px;height:14px;padding:1px;" src=t.logo_path alt="" />
                                                    {t.name}
                                                </span>
                                            }).collect_view()}
                                        </div>
                                        <div class="card-footer">
                                            <span>{format!("★ {} · Forks {}", format_count(p.stars), format_count(p.forks))}</span>
                                            <button class="btn btn-sm btn-primary" on:click=move |_| on_select_exhibit(id.clone())>
                                                "Inspect & Browse Code"
                                            </button>
                                        </div>
                                    </article>
                                }
                            }).collect_view().into_any()
                        }}
                    </div>
                </main>
            }.into_any(),
        }}

        // 3-Tab Exhibition Plaque Drawer (Overview + Live Code Explorer + Live Commits)
        {move || selected_exhibit.get().map(|exhibit| {
            let active_tab = RwSignal::new(PlaqueTab::Overview);
            let sync_loading = RwSignal::new(false);
            let sync_msg = RwSignal::new(Option::<String>::None);

            // Live Code Explorer state
            let tree_data = RwSignal::new(Option::<RepoTreeResponse>::None);
            let tree_loading = RwSignal::new(false);
            let tree_error = RwSignal::new(Option::<String>::None);
            let current_path = RwSignal::new(String::new());
            let open_file = RwSignal::new(Option::<RepoFileContentResponse>::None);
            let file_loading = RwSignal::new(false);

            let project = exhibit.project.clone();
            let project_id = project.id.clone();
            let project_id_for_tree = project.id.clone();
            let project_id_for_file = project.id.clone();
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

            let load_tree = move |path: String| {
                let pid = project_id_for_tree.clone();
                tree_loading.set(true);
                tree_error.set(None);
                open_file.set(None);
                current_path.set(path.clone());
                spawn_local(async move {
                    match api::fetch_project_tree(&pid, &path).await {
                        Ok(data) => tree_data.set(Some(data)),
                        Err(e) => tree_error.set(Some(e)),
                    }
                    tree_loading.set(false);
                });
            };

            let load_file = move |path: String| {
                let pid = project_id_for_file.clone();
                file_loading.set(true);
                tree_error.set(None);
                spawn_local(async move {
                    match api::fetch_project_file(&pid, &path).await {
                        Ok(file) => open_file.set(Some(file)),
                        Err(e) => tree_error.set(Some(e)),
                    }
                    file_loading.set(false);
                });
            };

            let load_tree_tab = load_tree.clone();
            let load_tree_commits = load_tree.clone();
            let load_tree_up = load_tree.clone();
            let load_tree_dir = load_tree.clone();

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
                            </div>
                            <button class="btn btn-sm" on:click=move |_| on_close_plaque()>"Close (Esc)"</button>
                        </div>

                        <div class="plaque-tabs" role="tablist">
                            <button
                                class=move || if active_tab.get() == PlaqueTab::Overview { "plaque-tab active" } else { "plaque-tab" }
                                on:click=move |_| active_tab.set(PlaqueTab::Overview)
                            >
                                "Overview"
                            </button>
                            <button
                                class=move || if active_tab.get() == PlaqueTab::Code { "plaque-tab active" } else { "plaque-tab" }
                                on:click=move |_| {
                                    active_tab.set(PlaqueTab::Code);
                                    if tree_data.get_untracked().is_none() {
                                        load_tree_tab(String::new());
                                    }
                                }
                            >
                                "Code Explorer"
                            </button>
                            <button
                                class=move || if active_tab.get() == PlaqueTab::Commits { "plaque-tab active" } else { "plaque-tab" }
                                on:click=move |_| {
                                    active_tab.set(PlaqueTab::Commits);
                                    if tree_data.get_untracked().is_none() {
                                        load_tree_commits(String::new());
                                    }
                                }
                            >
                                "Recent Commits"
                            </button>
                        </div>

                        {move || match active_tab.get() {
                            PlaqueTab::Overview => {
                                let desc = project.description.clone().unwrap_or_else(|| "No description provided.".into());
                                let lic = project.license.clone().unwrap_or_else(|| "Public".into());
                                let techs = project.technologies.clone();
                                let topics = project.topics.clone();
                                let langs = sorted_langs.clone();
                                let r_url = repo_url.clone();
                                let h_url = homepage_url.clone();
                                let eid = exhibit_id.clone();
                                let pid = project_id.clone();
                                let r_html = readme_html.clone();
                                let branch = project.default_branch.clone().unwrap_or_else(|| "main".into());
                                let synced = project.last_synced_at.clone();

                                view! {
                                    <p style="margin:0;color:var(--text-secondary);">{desc}</p>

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
                                            <div class="v" style="font-size:0.84rem;">{lic}</div>
                                        </div>
                                    </div>

                                    <div class="badge-row">
                                        {techs.into_iter().map(|t| view! {
                                            <span class="badge">
                                                <img class="tech-icon-sm" style="width:15px;height:15px;" src=t.logo_path alt="" />
                                                {t.name}
                                            </span>
                                        }).collect_view()}
                                        {topics.into_iter().take(5).map(|tp| view! {
                                            <span class="badge badge-gold">{format!("#{tp}")}</span>
                                        }).collect_view()}
                                    </div>

                                    {(!langs.is_empty() && total_lang_bytes > 0).then(|| {
                                        let bar = langs.clone();
                                        view! {
                                            <div>
                                                <div class="lang-bar">
                                                    {bar.into_iter().take(5).enumerate().map(|(i, (_, v))| {
                                                        let pct = (v as f64 / total_lang_bytes as f64) * 100.0;
                                                        let palette = ["#C9A86A", "#568BFF", "#9567FF", "#65B891", "#DEA584"];
                                                        view! { <span style=format!("width:{pct:.1}%;background:{};", palette[i % palette.len()])></span> }
                                                    }).collect_view()}
                                                </div>
                                                <div class="badge-row" style="margin-top:0.4rem;">
                                                    {langs.into_iter().take(5).map(|(n, v)| {
                                                        let pct = (v as f64 / total_lang_bytes as f64) * 100.0;
                                                        view! { <span class="badge">{format!("{n} {pct:.0}%")}</span> }
                                                    }).collect_view()}
                                                </div>
                                            </div>
                                        }
                                    })}

                                    <div style="display:flex;flex-wrap:wrap;gap:0.5rem;">
                                        <a class="btn btn-primary" href=r_url target="_blank" rel="noopener noreferrer">"Open on GitHub"</a>
                                        {h_url.map(|d| view! { <a class="btn" href=d target="_blank" rel="noopener noreferrer">"Live Demo"</a> })}
                                        <button class="btn" on:click=move |_| {
                                            bridge::copy_exhibit_share_link(&eid);
                                            sync_msg.set(Some("Exhibit link copied.".into()));
                                        }>"Copy Link"</button>
                                        <button class="btn" disabled=move || sync_loading.get() on:click=move |_| {
                                            let p = pid.clone();
                                            sync_loading.set(true);
                                            sync_msg.set(None);
                                            spawn_local(async move {
                                                match api::sync_project_metadata(&p).await {
                                                    Ok(_) => {
                                                        sync_msg.set(Some("Synced live metadata from GitHub.".into()));
                                                        reload_museum();
                                                    }
                                                    Err(e) => sync_msg.set(Some(format!("Sync failed: {e}"))),
                                                }
                                                sync_loading.set(false);
                                            });
                                        }>
                                            {move || if sync_loading.get() { "Syncing…" } else { "Sync GitHub" }}
                                        </button>
                                    </div>

                                    {move || sync_msg.get().map(|m| view! { <div class="alert alert-info">{m}</div> })}

                                    <div style="font-family:var(--font-mono);font-size:0.72rem;color:var(--text-muted);">
                                        {format!("Branch: {branch} · Synced (UTC): {synced}")}
                                    </div>

                                    {r_html.map(|html| view! { <div class="readme-box" inner_html=html></div> })}
                                }.into_any()
                            }

                            PlaqueTab::Code => {
                                let up_fn = load_tree_up.clone();
                                let dir_fn = load_tree_dir.clone();
                                let file_fn = load_file.clone();
                                view! {
                                    <div class="code-explorer">
                                        <div style="display:flex;align-items:center;justify-content:space-between;gap:0.5rem;">
                                            <span style="font-family:var(--font-mono);font-size:0.78rem;color:var(--gold);">
                                                {move || {
                                                    let p = current_path.get();
                                                    if p.is_empty() { "/ (root)".to_string() } else { format!("/{p}") }
                                                }}
                                            </span>
                                            {move || (!current_path.get().is_empty() || open_file.get().is_some()).then(|| {
                                                let up = up_fn.clone();
                                                view! {
                                                    <button class="btn btn-sm" on:click=move |_| {
                                                        if open_file.get_untracked().is_some() {
                                                            open_file.set(None);
                                                        } else {
                                                            let cur = current_path.get_untracked();
                                                            let parent = cur.rsplit_once('/').map(|(a, _)| a.to_string()).unwrap_or_default();
                                                            up(parent);
                                                        }
                                                    }>
                                                        "← Back"
                                                    </button>
                                                }
                                            })}
                                        </div>

                                        {move || tree_error.get().map(|e| view! { <div class="alert alert-error">{e}</div> })}

                                        {move || if file_loading.get() || tree_loading.get() {
                                            view! { <p style="color:var(--text-secondary);">"Fetching live repository files from GitHub…"</p> }.into_any()
                                        } else if let Some(file) = open_file.get() {
                                            let numbered = file.content.lines().enumerate()
                                                .map(|(i, line)| format!("{:>4} │ {}", i + 1, line))
                                                .collect::<Vec<_>>()
                                                .join("\n");
                                            view! {
                                                <div>
                                                    <div style="font-family:var(--font-mono);font-size:0.74rem;color:var(--text-secondary);margin-bottom:0.4rem;">
                                                        {format!("{} ({} bytes){}", file.path, file.size, if file.truncated { " · truncated" } else { "" })}
                                                    </div>
                                                    <pre class="code-viewer"><code>{numbered}</code></pre>
                                                </div>
                                            }.into_any()
                                        } else if let Some(tree) = tree_data.get() {
                                            let dfn = dir_fn.clone();
                                            let ffn = file_fn.clone();
                                            view! {
                                                <div class="file-list">
                                                    {tree.entries.into_iter().map(|entry| {
                                                        let is_dir = entry.entry_type == "dir";
                                                        let path = entry.path.clone();
                                                        let d = dfn.clone();
                                                        let f = ffn.clone();
                                                        view! {
                                                            <button
                                                                class="file-row"
                                                                on:click=move |_| {
                                                                    if is_dir { d(path.clone()); } else { f(path.clone()); }
                                                                }
                                                            >
                                                                <span>{if is_dir { format!("📁 {}/", entry.name) } else { format!("📄 {}", entry.name) }}</span>
                                                                <span style="color:var(--text-muted);">
                                                                    {if is_dir { "dir".to_string() } else { format!("{} B", entry.size) }}
                                                                </span>
                                                            </button>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        } else {
                                            view! { <p style="color:var(--text-secondary);">"No files loaded."</p> }.into_any()
                                        }}
                                    </div>
                                }.into_any()
                            }

                            PlaqueTab::Commits => view! {
                                <div class="commit-list">
                                    {move || if tree_loading.get() {
                                        view! { <p style="color:var(--text-secondary);">"Loading recent GitHub commits…"</p> }.into_any()
                                    } else if let Some(tree) = tree_data.get() {
                                        if tree.commits.is_empty() {
                                            return view! { <p style="color:var(--text-secondary);">"No recent commits returned."</p> }.into_any();
                                        }
                                        tree.commits.into_iter().map(|c| view! {
                                            <div class="commit-card">
                                                <div>
                                                    <div style="font-size:0.86rem;color:var(--text-primary);">{c.message}</div>
                                                    <div style="font-family:var(--font-mono);font-size:0.72rem;color:var(--text-muted);margin-top:0.2rem;">
                                                        {format!("{} · {}", c.author, c.date)}
                                                    </div>
                                                </div>
                                                <a class="badge badge-gold" href=c.url target="_blank" rel="noopener noreferrer">{c.sha}</a>
                                            </div>
                                        }).collect_view().into_any()
                                    } else {
                                        view! { <p style="color:var(--text-secondary);">"No commits loaded."</p> }.into_any()
                                    }}
                                </div>
                            }.into_any(),
                        }}
                    </aside>
                </div>
            }
        })}

        // Import Single Repository Modal
        {move || show_import_modal.get().then(|| {
            let repo_url = RwSignal::new(String::new());
            let room_choice = RwSignal::new(String::new());
            let pedestal_choice = RwSignal::new("brushed-bronze".to_string());
            let submitting = RwSignal::new(false);
            let error_msg = RwSignal::new(Option::<String>::None);

            view! {
                <div class="modal-backdrop" role="dialog" aria-modal="true" on:click=move |_| show_import_modal.set(false)>
                    <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                        <div style="display:flex;justify-content:space-between;align-items:center;">
                            <h2 style="font-family:var(--font-serif);margin:0;font-size:1.7rem;">"Import GitHub Repository"</h2>
                            <button class="btn btn-sm btn-ghost" on:click=move |_| show_import_modal.set(false)>"Close"</button>
                        </div>
                        <div class="form-field">
                            <label class="form-label" for="import-url">"Public GitHub URL"</label>
                            <input
                                id="import-url"
                                class="input"
                                type="url"
                                placeholder="https://github.com/owner/repository"
                                prop:value=move || repo_url.get()
                                on:input=move |ev| repo_url.set(event_target_value(&ev))
                            />
                        </div>
                        <div style="display:grid;grid-template-columns:1fr 1fr;gap:0.7rem;">
                            <div class="form-field">
                                <label class="form-label" for="import-room">"Wing"</label>
                                <select id="import-room" class="select" prop:value=move || room_choice.get() on:change=move |ev| room_choice.set(event_target_value(&ev))>
                                    <option value="">"Auto-assign"</option>
                                    <option value="main-hall">"Main Hall"</option>
                                    <option value="language-gallery">"Language Gallery"</option>
                                    <option value="framework-hall">"Framework Hall"</option>
                                    <option value="experimental-wing">"Experimental Wing"</option>
                                </select>
                            </div>
                            <div class="form-field">
                                <label class="form-label" for="import-pedestal">"Pedestal"</label>
                                <select id="import-pedestal" class="select" prop:value=move || pedestal_choice.get() on:change=move |ev| pedestal_choice.set(event_target_value(&ev))>
                                    {PedestalType::all().iter().map(|&p| view! { <option value=p.as_str()>{p.label()}</option> }).collect_view()}
                                </select>
                            </div>
                        </div>
                        {move || error_msg.get().map(|err| view! { <div class="alert alert-error">{err}</div> })}
                        <div style="display:flex;justify-content:flex-end;gap:0.5rem;">
                            <button class="btn" on:click=move |_| show_import_modal.set(false)>"Cancel"</button>
                            <button class="btn btn-primary" disabled=move || submitting.get() on:click=move |_| {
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
                                            active_museum_id.set("default".into());
                                            active_room.set(resp.exhibit.room.clone());
                                            selected_exhibit_id.set(Some(resp.exhibit.id.clone()));
                                            toast_message.set(Some(format!("Exhibited {}/{}.", resp.project.owner, resp.project.name)));
                                            load_museum_by_id("default".into());
                                        }
                                        Err(e) => error_msg.set(Some(e)),
                                    }
                                    submitting.set(false);
                                });
                            }>
                                {move || if submitting.get() { "Importing…" } else { "Import & Exhibit" }}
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
            let edit_exhibit_id = RwSignal::new(first_ex.map(|e| e.id.clone()).unwrap_or_default());
            let edit_room = RwSignal::new(first_ex.map(|e| e.room.clone()).unwrap_or_else(|| "main-hall".into()));
            let edit_pedestal = RwSignal::new(first_ex.map(|e| e.pedestal_type.clone()).unwrap_or_else(|| "obsidian".into()));
            let edit_featured = RwSignal::new(first_ex.map(|e| e.featured).unwrap_or(false));
            let status_msg = RwSignal::new(Option::<String>::None);

            view! {
                <div class="modal-backdrop" role="dialog" aria-modal="true" on:click=move |_| show_editor_modal.set(false)>
                    <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                        <div style="display:flex;justify-content:space-between;align-items:center;">
                            <h2 style="font-family:var(--font-serif);margin:0;font-size:1.7rem;">"Curator Editor"</h2>
                            <button class="btn btn-sm btn-ghost" on:click=move |_| show_editor_modal.set(false)>"Close"</button>
                        </div>

                        {if !admin_enabled {
                            view! {
                                <div class="alert alert-info">
                                    "Public editing is disabled. Set MUSEUM_ADMIN_TOKEN via Wrangler secrets to enable Curator controls."
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="form-field">
                                    <label class="form-label" for="admin-token">"Curator Token"</label>
                                    <input id="admin-token" class="input" type="password" placeholder="MUSEUM_ADMIN_TOKEN" prop:value=move || token_sig.get() on:input=move |ev| token_sig.set(event_target_value(&ev)) />
                                </div>
                                <div class="form-field">
                                    <label class="form-label" for="m-name">"Museum Name"</label>
                                    <input id="m-name" class="input" prop:value=move || name_sig.get() on:input=move |ev| name_sig.set(event_target_value(&ev)) />
                                </div>
                                <div class="form-field">
                                    <label class="form-label" for="m-accent">"Accent Palette"</label>
                                    <select id="m-accent" class="select" prop:value=move || accent_sig.get() on:change=move |ev| accent_sig.set(event_target_value(&ev))>
                                        <option value="#C9A86A">"Gallery Gold"</option>
                                        <option value="#568BFF">"Electric Blue"</option>
                                        <option value="#9567FF">"Exhibition Violet"</option>
                                        <option value="#65B891">"Emerald"</option>
                                        <option value="#DEA584">"Rust Copper"</option>
                                    </select>
                                </div>
                                <button class="btn btn-primary" on:click=move |_| {
                                    let mid = active_museum_id.get_untracked();
                                    let req = UpdateMuseumRequest {
                                        name: Some(name_sig.get()),
                                        description: Some(desc_sig.get()),
                                        theme: None,
                                        accent_color: Some(accent_sig.get()),
                                    };
                                    let tok = token_sig.get();
                                    spawn_local(async move {
                                        match api::update_museum_settings(&mid, &req, &tok).await {
                                            Ok(_) => { status_msg.set(Some("Museum updated.".into())); reload_museum(); }
                                            Err(e) => status_msg.set(Some(e)),
                                        }
                                    });
                                }>"Save Museum"</button>

                                <div class="form-field">
                                    <label class="form-label" for="ed-ex">"Customize Exhibit"</label>
                                    <select id="ed-ex" class="select" prop:value=move || edit_exhibit_id.get() on:change=move |ev| {
                                        let next_id = event_target_value(&ev);
                                        edit_exhibit_id.set(next_id.clone());
                                        if let Some(ex) = overview.get_untracked().and_then(|o| o.exhibits.into_iter().find(|e| e.id == next_id)) {
                                            edit_room.set(ex.room);
                                            edit_pedestal.set(ex.pedestal_type);
                                            edit_featured.set(ex.featured);
                                        }
                                    }>
                                        {move || overview.get().map(|o| o.exhibits.into_iter().map(|ex| view! {
                                            <option value=ex.id>{format!("{} ({})", ex.project.name, ex.room)}</option>
                                        }).collect_view())}
                                    </select>
                                    <div style="display:grid;grid-template-columns:1fr 1fr;gap:0.5rem;margin-top:0.35rem;">
                                        <select class="select" prop:value=move || edit_room.get() on:change=move |ev| edit_room.set(event_target_value(&ev))>
                                            {RoomKind::all().iter().map(|&r| view! { <option value=r.as_str()>{r.label()}</option> }).collect_view()}
                                        </select>
                                        <select class="select" prop:value=move || edit_pedestal.get() on:change=move |ev| edit_pedestal.set(event_target_value(&ev))>
                                            {PedestalType::all().iter().map(|&p| view! { <option value=p.as_str()>{p.label()}</option> }).collect_view()}
                                        </select>
                                    </div>
                                    <div style="display:flex;justify-content:space-between;align-items:center;margin-top:0.4rem;">
                                        <label style="display:inline-flex;gap:0.4rem;font-size:0.82rem;">
                                            <input type="checkbox" prop:checked=move || edit_featured.get() on:change=move |ev| edit_featured.set(event_target_checked(&ev)) />
                                            "Featured"
                                        </label>
                                        <button class="btn btn-sm" on:click=move |_| {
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
                                                    Ok(_) => { status_msg.set(Some("Exhibit updated.".into())); reload_museum(); }
                                                    Err(e) => status_msg.set(Some(e)),
                                                }
                                            });
                                        }>"Update Exhibit"</button>
                                    </div>
                                </div>

                                <div class="form-field">
                                    <label class="form-label" for="new-col">"New Collection"</label>
                                    <div style="display:flex;gap:0.5rem;">
                                        <input id="new-col" class="input" style="flex:1;" placeholder="Collection name" prop:value=move || new_col_name.get() on:input=move |ev| new_col_name.set(event_target_value(&ev)) />
                                        <button class="btn" on:click=move |_| {
                                            let req = CreateCollectionRequest { name: new_col_name.get(), description: Some("Curated collection".into()) };
                                            let tok = token_sig.get();
                                            spawn_local(async move {
                                                match api::create_collection(&req, &tok).await {
                                                    Ok(_) => { new_col_name.set(String::new()); status_msg.set(Some("Collection added.".into())); reload_museum(); }
                                                    Err(e) => status_msg.set(Some(e)),
                                                }
                                            });
                                        }>"Add"</button>
                                    </div>
                                </div>

                                {move || status_msg.get().map(|m| view! { <div class="alert alert-info">{m}</div> })}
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
