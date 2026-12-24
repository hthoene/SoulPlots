//! Condensing areas: lets the next plots move as soon as others have arrived.

use soulkit::message::{Message, Tone};
use soulkit_server::sdk::error;
use soulplots_core::store::Closed;
use soulplots_core::view::{View, WorkNo};
use soulplots_core::work::{Condensed, Next, Order, Work};

use super::Works;
use crate::files::now_ms;

/// Whether a work only lets others begin.
pub const fn is_one(work: &Work) -> bool {
    matches!(work.order, Order::Condense { .. })
}

impl Works {
    /// Goes on with the areas that are being condensed. Off the tick, as all plots are looked at.
    pub(super) fn condense(&self, view: &View) {
        let works = view.works().iter().filter(|(_, work)| is_one(work));
        for (number, work) in works {
            // The newest state is copied only if there is something to do.
            if super::runner::is_there(view, work) && view.next_moves(number) != Next::Wait {
                self.condense_on(number, work);
            }
        }
    }

    fn condense_on(&self, number: WorkNo, work: &Work) {
        let mut wrong = None;
        let done = self.areas().change(|view| {
            let done = view.condense_on(number, now_ms());
            done.map_err(|why| {
                wrong = Some(why);
                Closed
            })
        });
        match done {
            Ok(Some(done)) => self.say(work, condensed(&work.at.area, &done)),
            Ok(None) => {}
            Err(Closed) => {
                let area = &work.at.area;
                error!("plots of {area} cannot move, so it is not condensed further: {wrong:?}");
                self.forget(&[number]);
                self.say(
                    work,
                    Message::new("work.condense-failed")
                        .arg(area.to_string())
                        .tone(Tone::Error),
                );
            }
        }
    }
}

fn condensed(area: &str, done: &Condensed) -> Message {
    let stay = done.outside.plots;
    let key = if stay == 0 {
        "work.condensed"
    } else {
        "work.condensed-partly"
    };
    let line = Message::new(key)
        .arg(area.to_owned())
        .arg(done.moved.to_string());
    let line = line.arg(done.radius.to_string());
    if stay == 0 {
        line.tone(Tone::Done)
    } else {
        line.arg(stay.to_string()).tone(Tone::Done)
    }
}
