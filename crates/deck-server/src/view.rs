//! O que o aparelho recebe do perfil: só o necessário para desenhar.
//! Textos, caminhos e atalhos configurados nas teclas ficam no PC.

use deck_core::{Item, Kind, Profile, Show};
use serde_json::{json, Value};

pub fn profile(p: &Profile) -> Value {
    let pages: Vec<Value> = p
        .pages
        .iter()
        .map(|g| {
            json!({ "id": g.id, "name": g.name, "cols": g.cols, "rows": g.rows, "exit": p.has_exit(&g.id), "items": g.items.iter().map(item).collect::<Vec<_>>() })
        })
        .collect();
    json!({ "id": p.id, "name": p.name, "home": p.home, "pages": pages, "dials": p.shown_dials().iter().map(item).collect::<Vec<_>>() })
}

fn item(i: &Item) -> Value {
    let mut v = json!({
        "id": i.id, "x": i.x, "y": i.y, "w": i.w, "h": i.h, "label": i.label, "icon": i.icon, "color": i.color,
    });
    if !i.icons.is_empty() {
        v["icons"] = json!(i.icons);
    }
    match &i.kind {
        Kind::Button { hold, .. } => {
            v["type"] = "button".into();
            v["hold"] = (!hold.is_empty()).into();
        }
        Kind::Folder { page } => {
            v["type"] = "folder".into();
            v["page"] = page.clone().into();
        }
        Kind::Slider { .. } => v["type"] = "slider".into(),
        Kind::Knob { .. } => v["type"] = "knob".into(),
        Kind::Widget { show, minutes } => {
            v["type"] = "widget".into();
            v["show"] = json!(show);
            v["minutes"] = (*minutes).into();
            v["hold"] = matches!(show, Show::Timer | Show::Stopwatch | Show::Counter).into();
        }
    }
    v
}
