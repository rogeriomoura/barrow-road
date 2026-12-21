use barrow_proto::proto::{Gear, SelfView};
use barrow_proto::trade::{TradeAct, TradeLine, TradeSide, TradeStage, TradeView, Trading};
use winit::dpi::PhysicalPosition;
use winit::keyboard::{Key, NamedKey};

use crate::app::App;
use crate::hud::inventory::UiAction;
use crate::hud::trade::{can_accept, trade_action, trade_window};
use crate::icons::items::ALL_ITEMS;
use crate::layout::{frame_size, layout, HitBox};
use crate::net::Cmd;
use crate::sound::Sound;
use crate::tests::tiny_world;

const PACK: usize = 20;

fn side(lines: usize) -> TradeSide {
    TradeSide {
        lines: ALL_ITEMS
            .into_iter()
            .take(lines)
            .map(|kind| TradeLine {
                piece: Gear {
                    kind,
                    tier: 0,
                    grade: 0,
                },
                count: 1,
                was: 1,
                fresh: false,
            })
            .collect(),
        free: 4,
        fits: true,
        accepted: false,
    }
}

fn deal(stage: TradeStage, yours: usize, theirs: usize) -> TradeView {
    TradeView {
        id: 7,
        revision: 3,
        stage,
        with: "Bob".into(),
        level: 9,
        yours: side(yours),
        theirs: side(theirs),
        look: false,
    }
}

fn trader(trade: TradeView) -> SelfView {
    let mut you = tiny_world().you.unwrap();
    you.trade = Some(Trading::Open(trade));
    you
}

fn middle(hit: HitBox) -> PhysicalPosition<f64> {
    PhysicalPosition::new(
        f64::from(hit.x) + f64::from(hit.w) / 2.0,
        f64::from(hit.y) + f64::from(hit.h) / 2.0,
    )
}

#[test]
fn both_buttons_stay_in_view_with_full_packs_on_offer() {
    for (w, h) in [(720, 480), (1200, 800), (1440, 900)] {
        let size = frame_size(w, h, 1.0, 0);
        let layout = layout(size.width, size.height);
        for stage in [TradeStage::Offering, TradeStage::Confirming] {
            let window = trade_window(&layout, &deal(stage, PACK, PACK));
            for hit in [window.accept, window.leave] {
                assert!(hit.x >= layout.view_x, "{w}x{h} {stage:?}");
                assert!(hit.x + hit.w <= layout.view_x + layout.view_w);
                assert!(
                    hit.y >= layout.view_y && hit.y + hit.h <= layout.view_y + layout.view_h,
                    "{w}x{h} {stage:?}: {} of {}",
                    hit.y + hit.h,
                    layout.view_h
                );
            }
        }
    }
}

#[test]
fn accept_names_the_offers_on_screen_and_waits_until_they_can_be_read() {
    let size = frame_size(1200, 800, 1.0, 0);
    let layout = layout(size.width, size.height);
    let trade = deal(TradeStage::Offering, 1, 2);
    let at = middle(trade_window(&layout, &trade).accept);
    assert!(can_accept(&trade));
    assert!(matches!(
        trade_action(&layout, &trader(trade.clone()), at),
        Some(UiAction::Trade(TradeAct::Accept {
            trade: 7,
            revision: 3
        }))
    ));
    let fresh = TradeView {
        look: true,
        ..trade
    };
    assert!(!can_accept(&fresh));
    assert!(!matches!(
        trade_action(&layout, &trader(fresh), at),
        Some(UiAction::Trade(_))
    ));
}

#[test]
fn escape_leaves_the_trade() {
    let (cmds, mut sent) = tokio::sync::mpsc::unbounded_channel();
    let (_, incoming) = std::sync::mpsc::channel();
    let mut view = tiny_world();
    view.you = Some(trader(deal(TradeStage::Offering, 1, 0)));
    let silent = Sound::posting(std::sync::mpsc::channel().0, None);
    let mut app = App::new("Ada".into(), view, cmds, incoming, silent);
    app.key(&Key::Named(NamedKey::Escape), true, false);
    assert!(matches!(
        sent.try_recv(),
        Ok(Cmd::Trade {
            act: TradeAct::Leave { trade: 7 }
        })
    ));
}
