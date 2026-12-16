//! Pictures as data: URLs, and the full-size picture viewer.

use crate::icons::Icon;
use crate::ui::Ui;
use base64::Engine;
use dioxus::prelude::*;
use p2p_core::images as img;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// A character's picture (`imagePathN`, relative to the data folder) as a
/// data: URL. The file can be replaced under the same name, so the cache
/// also goes by its modified time.
pub fn portrait_url(data: &std::path::Path, rel: &str) -> Option<String> {
    static PORTRAITS: LazyLock<Mutex<HashMap<PathBuf, (std::time::SystemTime, String)>>> =
        LazyLock::new(Default::default);
    let file = p2p_core::characters::image_file(data, rel).filter(|_| !rel.is_empty())?;
    let modified = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
    let mut cache = PORTRAITS.lock().ok()?;
    if let Some((at, url)) = cache.get(&file) {
        if *at == modified {
            return Some(url.clone());
        }
    }
    let url = file_data_url(&file, rel)?;
    cache.insert(file, (modified, url.clone()));
    Some(url)
}

/// A file as a data: URL, typed by `name`'s extension; None if unreadable.
pub fn file_data_url(file: &std::path::Path, name: &str) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    Some(format!(
        "data:{};base64,{}",
        img::mime_for(name),
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// What the full-size viewer shows.
#[derive(Clone, PartialEq)]
pub struct Viewer {
    pub title: String,
    /// The picture's alt text, and the name under "Image not found".
    pub alt: String,
    pub path: String,
    pub src: Option<String>,
}

/// The picture over the whole window; closes on its X or a click outside
/// the box.
#[component]
pub fn ImageViewer() -> Element {
    let mut ui = use_context::<Ui>();
    let Some(Viewer {
        title,
        alt,
        path,
        src,
    }) = ui.viewer.read().clone()
    else {
        return rsx! {};
    };
    rsx! {
        div {
            class: "image-viewer-overlay",
            onclick: move |_| ui.viewer.set(None),
            div {
                class: "image-viewer-content",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "image-viewer-header",
                    h3 { "{title}" }
                    button {
                        "data-action": "close",
                        title: "Close",
                        onclick: move |_| ui.viewer.set(None),
                        Icon { name: "x" }
                    }
                }
                div { class: "image-viewer-loading",
                    if let Some(src) = src {
                        img {
                            src,
                            alt: "{alt}",
                            style: "max-width: 100%; max-height: 70vh; object-fit: contain;",
                        }
                    } else {
                        div { style: "display: flex; align-items: center; justify-content: center; height: 200px; color: rgb(136, 136, 136); font-size: 16px;",
                            div { style: "text-align: center;",
                                div { style: "margin-bottom: 10px;", "⚠️" }
                                div { "Image not found" }
                                div { style: "font-size: 12px; margin-top: 5px;", "{alt}" }
                            }
                        }
                    }
                }
                if !path.is_empty() {
                    div { class: "image-viewer-info", "Path: {path}" }
                }
            }
        }
    }
}
