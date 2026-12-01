use eframe::egui;
use crate::domain::model::ModelBenchmark;
use crate::presentation::components::detail_view::render_detail_panel;
use crate::presentation::i18n::Language;

const REQ_OPEN_DETAIL_KEY: &str = "req_open_detail_modal";
const LAST_CLICK_STATE_KEY: &str = "model_last_click_state";

#[derive(Clone)]
struct LastClickState {
    model_id: String,
    pos: Option<egui::Pos2>,
    time: f64,
}

/// Handles single-click model selection and verified same-target double-click modal opening.
/// Prevents false-positive double-clicks when moving quickly across different rows or distant cells.
pub fn handle_model_click(
    ctx: &egui::Context,
    model_id: &str,
    pos: Option<egui::Pos2>,
    clicked: bool,
    double_clicked: bool,
    selected_model_id: &mut Option<String>,
) {
    if !clicked && !double_clicked {
        return;
    }
    *selected_model_id = Some(model_id.to_string());
    let now = ctx.input(|i| i.time);
    let prev = ctx.memory_mut(|m| m.data.get_temp::<LastClickState>(egui::Id::new(LAST_CLICK_STATE_KEY)));

    let same_target = prev.as_ref().is_some_and(|p| {
        p.model_id == model_id
            && (now - p.time) <= 0.55
            && match (p.pos, pos) {
                (Some(a), Some(b)) => a.distance(b) <= 18.0,
                _ => true,
            }
    });

    if same_target || (double_clicked && prev.as_ref().is_none_or(|p| p.model_id == model_id && match (p.pos, pos) {
        (Some(a), Some(b)) => a.distance(b) <= 18.0,
        _ => true,
    })) {
        request_open_detail_modal(ctx);
    }

    ctx.memory_mut(|m| {
        m.data.insert_temp(
            egui::Id::new(LAST_CLICK_STATE_KEY),
            LastClickState { model_id: model_id.to_string(), pos, time: now },
        );
    });
}

/// Signals that the user double-clicked or explicitly requested opening the floating model details modal.
pub fn request_open_detail_modal(ctx: &egui::Context) {
    ctx.memory_mut(|m| m.data.insert_temp(egui::Id::new(REQ_OPEN_DETAIL_KEY), true));
}

/// Consumes any pending floating model detail modal open request from the current frame.
pub fn consume_detail_modal_request(ctx: &egui::Context) -> bool {
    ctx.memory_mut(|m| m.data.remove_temp::<bool>(egui::Id::new(REQ_OPEN_DETAIL_KEY)))
        .unwrap_or(false)
}

/// Renders the full model inspection card inside a movable, resizable floating window.
pub fn render_floating_detail_modal(
    ctx: &egui::Context,
    model: &ModelBenchmark,
    is_open: &mut bool,
    lang: Language,
) {
    if !*is_open {
        return;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *is_open = false;
        return;
    }

    let title = format!("{} — {}", model.name, model.modality.tag_short());
    let mut keep_open = *is_open;
    let mut close_proxy = Some(model.id.clone());
    let max_h = (ctx.screen_rect().height() * 0.84).max(360.0);
    let max_w = (ctx.screen_rect().width() * 0.88).max(520.0);

    let win_resp = egui::Window::new(title)
        .id(egui::Id::new("floating_model_detail_modal"))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(true)
        .movable(true)
        .default_pos(ctx.screen_rect().center())
        .pivot(egui::Align2::CENTER_CENTER)
        .default_size(egui::vec2(780.0_f32.min(max_w), 520.0_f32.min(max_h)))
        .max_height(max_h)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("floating_model_detail_scroll").show(ui, |ui| {
                render_detail_panel(ui, model, &mut close_proxy, lang);
            });
        });

    if let Some(resp) = win_resp {
        ctx.memory_mut(|m| m.data.insert_temp(egui::Id::new("tour_result_detail_panel"), resp.response.rect));
    }

    if !keep_open || close_proxy.is_none() {
        *is_open = false;
    }
}
