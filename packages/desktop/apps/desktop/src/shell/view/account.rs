//! Window-level account entry, independent of Home, new drafts and restored tabs.

use std::time::Duration;

use opencode_kernel::{AppOverlays, KernelBuilder, OverlayRegistration, Slot};
use opencode_ui::brand;
use opencode_ui::widgets::{DialogSize, Fit, dialog_window, modal_with_scrim, sized};
use rune::time::Instant;

use super::*;

const ID: &str = "dialog.nolimitsai.sign-in";
const PROVIDER: &str = "nolimitsai";
const SIGN_IN: &str = "Sign in with NoLimitsAI";
static PROMPT: Slot<Prompt> = Slot::new();

#[derive(Clone, Copy, Default, PartialEq)]
enum Prompt {
    #[default]
    Launch,
    Checking(Instant),
    Visible,
    Done,
}

enum Event { Ready, SignedOut, SignedIn, Skip, SignIn }
enum Effect { Sync, Show, Close, Connect, None }

fn step(state: &mut Prompt, event: Event) -> Effect {
    let (next, effect) = match (*state, event) {
        (Prompt::Launch, Event::Ready) => (Prompt::Checking(Instant::now()), Effect::Sync),
        (Prompt::Launch | Prompt::Checking(_), Event::SignedOut) => (Prompt::Visible, Effect::Show),
        (Prompt::Launch | Prompt::Checking(_), Event::SignedIn) => (Prompt::Done, Effect::None),
        (Prompt::Visible, Event::Skip | Event::SignedIn) => (Prompt::Done, Effect::Close),
        (Prompt::Visible, Event::SignIn) => (Prompt::Done, Effect::Connect),
        _ => return Effect::None,
    };
    *state = next;
    effect
}

pub(super) fn local(s: &App) -> bool {
    s.live() && !s.window.is_settings() && !crate::servers::has_explicit_server()
        && crate::servers::runtime::is_local_sidecar(crate::servers::runtime::active(s))
}

fn connected(s: &App) -> Option<bool> {
    let list = s.integrations(None)?;
    let item = list.iter().find(|i| i.id == PROVIDER)?;
    Some(item.connections.iter().any(|c| c.credential && c.status.is_none()))
}

fn account(s: &mut App, tx: &mut Tx) {
    if !local(s) { return; }
    if connected(s) == Some(true) {
        s.open_connect_accounts(PROVIDER, true, tx);
    } else {
        s.open_connect(Some(PROVIDER), true, tx);
    }
}

fn dispatch(s: &mut App, event: Event, tx: &mut Tx) {
    match step(s.kernel.slots.get_mut(&PROMPT), event) {
        Effect::Sync => {
            s.sync_catalogs(None);
            tx.wake_after(Duration::from_secs(3));
        }
        Effect::Show => {
            s.on_overlay_opened(ID, tx.focused().map(str::to_owned));
            s.composer.focused = false;
            tx.instant();
        }
        Effect::Close => {
            s.on_overlay_closed(ID);
            if let Some(focus) = s.kernel.overlays.take_dismissed_focus(ID) {
                tx.return_focus(focus, tx.focus_visible());
            }
            tx.instant();
        }
        Effect::Connect => {
            s.on_overlay_closed(ID);
            account(s, tx);
            tx.instant();
        }
        Effect::None => {}
    }
}

fn poll(s: &mut App, _: f64, tx: &mut Tx) -> bool {
    let state = *s.kernel.slots.untracked(&PROMPT);
    if state == Prompt::Done { return false; }
    if state == Prompt::Visible {
        if !local(s) || connected(s) == Some(true) {
            dispatch(s, Event::SignedIn, tx);
            return true;
        }
        return false;
    }
    if !local(s) || s.settings_open() || s.fixture_run.stage.is_some() || !s.kernel.overlays.is_empty()
        || !s.kernel.slots.untracked(&splash::SPLASH).is_revealed() || crate::launch::offline(s)
        || crate::launch::waiting(s) || crate::servers::connect_screen::should_show(s)
    {
        return false;
    }
    let event = match (connected(s), state) {
        (Some(true), _) => Event::SignedIn,
        (Some(false), _) => Event::SignedOut,
        (None, Prompt::Launch) => Event::Ready,
        // A cold engine can return an empty catalog before provider activation.
        (None, Prompt::Checking(start)) if start.elapsed() >= Duration::from_secs(3) => Event::SignedOut,
        _ => return false,
    };
    dispatch(s, event, tx);
    true
}

fn visible(s: &App) -> bool { *s.kernel.slots.get(&PROMPT) == Prompt::Visible }

fn skip(s: &mut App, tx: &mut Tx) { dispatch(s, Event::Skip, tx); }

fn prompt(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    if !visible(s) { return Vec::new(); }
    let p = &pal(s.dark(cx));
    let primary = row().key("nl-sign-in").role("button").label_static(SIGN_IN)
        .focusable(true).autofocus().w_full().h(44.0).center().radius(6.0)
        .fill(brand::ice()).hover(Color::WHITE.alpha(0.22)).press(brand::on_ice().alpha(0.12))
        .on_press(|s: &mut App, tx: &mut Tx| dispatch(s, Event::SignIn, tx))
        .child(text(SIGN_IN).font(TextStyle::new(15.0, 640.0).lh(22.0)).color(brand::on_ice()));
    let later = row().key("nl-later").role("button").label_static("Not now").focusable(true)
        .w_full().h(36.0).center().radius(6.0).hover(Color::WHITE.alpha(0.07)).on_press(skip)
        .child(text("Not now").font(UI_MED).color(brand::muted()));
    let card = col().key("nl-welcome").role("dialog").label_static(SIGN_IN).radius(8.0)
        .fill(brand::panel()).border(1.0, brand::line()).elevate(p.overlay)
        .modal_tx(true, skip).items_center().px(28.0).pt(32.0).pb(16.0)
        .child(brand::wordmark(true, 28.0))
        .child(text("Sign in to use your models and wallet on this device.")
            .font(TextStyle::new(14.0, 440.0).lh(21.0)).color(brand::muted()).wrap().align(Align::Center).mt(16.0))
        .child(primary.mt(26.0)).child(later.mt(6.0));
    let card = sized(card, DialogSize::Normal, Fit::Content, dialog_window(cx, s.effective_zoom()));
    modal_with_scrim("nl-sign-in-dialog", brand::ink(), card, None)
}

pub(crate) fn register(builder: &mut KernelBuilder<App>) {
    builder.register_slot(&PROMPT);
    builder.schedule(crate::tick::stage::REACT_SHELL, "nolimitsai.sign-in", poll).after("splash.poll");
    builder.register_overlay(OverlayRegistration::<App>::new(ID)
        .with_is_open(visible)
        .with_render(crate::overlays::layer::DIALOG, prompt)
        .with_dismiss(skip)
        .with_key(|s, ev, tx| {
            if !visible(s) { return false; }
            match ev.key {
                Key::Escape => skip(s, tx),
                Key::Enter if tx.focused() == Some("nl-later") => skip(s, tx),
                Key::Enter => dispatch(s, Event::SignIn, tx),
                _ => return false,
            }
            true
        }));
}

pub(super) fn sidebar(s: &App, p: &Pal) -> Option<El> {
    if !local(s) { return None; }
    let label = if connected(s) == Some(true) { "NoLimitsAI account" } else { SIGN_IN };
    Some(row().key("nl-sidebar-account").role("button").label_static(label).help(label)
        .w_full().h(36.0).mt(6.0).px(8.0).gap(6.0).center_y().radius(6.0).focus_inset(p)
        .hover(p.hover).press(p.pressed).on_press(account)
        .child(brand::mark(21.0)).child(text(label).font(UI_MED).color(p.text).shrink().truncate()))
}

pub(super) fn actions(s: &App, p: &Pal) -> El {
    let connected = connected(s) == Some(true);
    let kit = crate::palette::kit(p);
    let sign_in = crate::widgets::button(if connected { "My account" } else { SIGN_IN },
        if connected { rune_kit::ButtonVariant::Neutral } else { rune_kit::ButtonVariant::Contrast })
        .on_press(account).build(&kit).key("nl-account");
    let wallet = crate::widgets::button("Top up", rune_kit::ButtonVariant::Neutral)
        .on_press(|_: &mut App, tx: &mut Tx| {
            crate::open_in::open_external(tx, "https://nolimitsai.net/dashboard?tab=wallet");
        }).build(&kit).key("nl-wallet");
    row().center_y().gap(8.0).wrap().child(sign_in).child(wallet)
}
