//! The LocalSend card as it is drawn: one centred card over the panes, on the window's own scrim.
use crate::g2::file_ops::palette::CardPalette;
use crate::state::Shell;
use flea::ui_logic_file_ops::card::scrim_alpha;
use gpui::{
    div, prelude::*, px, AnyElement, App, ClickEvent, Context, Div, FontWeight, SharedString,
    Stateful, Window,
};

// The card is a device list, so it is written in the width a device name wants plus its sentence.
const WIDTH: f32 = 380.;
const ROW: f32 = 28.;
const PAD: f32 = 16.;
const GAP: f32 = 8.;

impl Shell {
    /// The card's layer, or None while no card stands. Drawn last, over every other layer.
    pub(crate) fn localsend_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.localsend_showing() {
            return None;
        }
        let theme = cx
            .try_global::<crate::palette::Theme>()
            .copied()
            .unwrap_or_default();
        let palette =
            CardPalette::from_theme(&window.text_style(), theme, crate::compositor::corner(cx));
        let i18n = self.locale.catalog.clone();
        // Read the card out first, so its own click handlers may take the shell back.
        let (caption, urgent, shows, cursor, sending, pickable) = {
            let card = &self.menu.providers.localsend.model;
            (
                card.caption(&i18n),
                card.phase.urgent(),
                card.shows.clone(),
                card.cursor,
                card.phase.sending(),
                card.phase.pickable(),
            )
        };
        let ink = if urgent {
            palette.error_on_surface
        } else {
            palette.muted
        };
        let body = div()
            .w(px(WIDTH))
            .p(px(PAD))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .bg(palette.surface)
            .border_1()
            .border_color(palette.muted_frame)
            .rounded(px(palette.radius))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(palette.foreground)
                    .child(SharedString::from(i18n.tr("menu.row.localsend"))),
            )
            .child(div().h(px(1.)).bg(palette.muted_frame.opacity(0.4)))
            .when(!caption.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(px(13.))
                        .text_color(ink)
                        .child(SharedString::from(caption)),
                )
            })
            .children(shows.iter().enumerate().map(|(index, show)| {
                let picked = cursor == index;
                peer_row(
                    index,
                    show,
                    picked,
                    &palette,
                    cx.listener(move |shell, _, window, cx| {
                        shell.localsend_row(index, window, cx);
                    }),
                )
            }))
            // The mouse way out, beside the look: Close at rest, Cancel once a transfer is out —
            // the same route Escape takes, so a transfer still out ends its job first.
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(GAP))
                    .when(!sending, |row| {
                        row.child(button(
                            "localsend-scan-again",
                            &i18n.tr("menu.localsend.scan_again"),
                            !pickable,
                            &palette,
                            cx.listener(|shell, _, window, cx| {
                                let effects = shell.menu.providers.localsend.model.scan_again();
                                shell.localsend_effects(effects, window, cx);
                            }),
                        ))
                    })
                    .child(button(
                        "localsend-leave",
                        &i18n.tr(if sending {
                            "menu.localsend.cancel"
                        } else {
                            "menu.localsend.close"
                        }),
                        false,
                        &palette,
                        cx.listener(|shell, _, window, cx| {
                            let effects = shell.menu.providers.localsend.model.leave();
                            shell.localsend_effects(effects, window, cx);
                        }),
                    )),
            );
        Some(frame(&palette, body).into_any_element())
    }

    /// A device row's click: the cursor goes there and the send starts, as a menu leaf would.
    fn localsend_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let effects = {
            let card = &mut self.menu.providers.localsend.model;
            if index < card.peers.len() {
                card.cursor = index;
            }
            card.confirm()
        };
        self.localsend_effects(effects, window, cx);
    }
}

// The card over the whole window, eating every click behind it. Its own id rather than the file
// operation scrim's, since a card may stand over a transfer the person started earlier.
fn frame(palette: &CardPalette, card: Div) -> Stateful<Div> {
    div()
        .id("localsend-card-scrim")
        .debug_selector(|| "localsend-card-scrim".into())
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .bg(palette.background.opacity(scrim_alpha(0)))
        .flex()
        .items_center()
        .justify_center()
        .child(card)
}

// One device: the cursor's is the one Enter would send, so it wears the accent behind it.
fn peer_row(
    index: usize,
    peer: &str,
    cursor: bool,
    palette: &CardPalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let name = format!("localsend-peer-{index}");
    div()
        .id(SharedString::from(name.clone()))
        .debug_selector(move || name.clone())
        .h(px(ROW))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(palette.radius))
        .text_size(px(13.))
        .text_color(palette.foreground)
        .when(cursor, |row| row.bg(palette.accent_frame.opacity(0.24)))
        .child(SharedString::from(peer.to_string()))
        .on_click(on_click)
}

// The buttons the card carries: another look, and the way out. Each keeps its own id.
fn button(
    id: &'static str,
    label: &str,
    primary: bool,
    palette: &CardPalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .h(px(ROW))
        .px(px(12.))
        .self_start()
        .flex()
        .items_center()
        .rounded(px(palette.radius))
        .border_1()
        .border_color(if primary {
            palette.accent_frame
        } else {
            palette.muted_frame
        })
        .text_size(px(13.))
        .text_color(palette.foreground)
        .child(SharedString::from(label.to_string()))
        .on_click(on_click)
}
