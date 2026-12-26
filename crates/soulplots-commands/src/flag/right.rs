//! Who may set which flag to which value.

use soulkit::message::Message;
use soulplots_core::flag::Value;
use soulplots_core::plot::AnyFlag;

use crate::{Asker, access, packs};

/// The permission to change a flag at all.
pub fn node(flag: &AnyFlag) -> String {
    format!("soulplots.set.flag.{}", flag.name())
}

/// Whether the sender may give a flag this value: every value has its own permission, a number
/// that of any higher one, and each entry of a list its own.
pub fn check(caller: Asker<'_>, flag: &AnyFlag, value: &Value) -> Result<(), Message> {
    let node = node(flag);
    access::needs(caller, &node)?;
    let every = format!("{node}.*");
    if access::may(caller, &every) {
        return Ok(());
    }
    if packs::has_value(caller, &node, value) {
        return Ok(());
    }
    let one = |value: &str| access::needs(caller, &format!("{node}.{value}"));
    match value {
        Value::Switch(_) | Value::Choice(_) => one(&value.to_string()),
        Value::Whole(number) => up_to(caller, &node, *number),
        Value::Interval { amount, .. } => up_to(caller, &node, *amount),
        Value::Decimal(number) => {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a number too large becomes the largest one"
            )]
            let number = number.get().ceil() as u32;
            up_to(caller, &node, number)
        }
        Value::Blocks(_) | Value::Words(_) => value.entries().into_iter().try_for_each(one),
        Value::Text(_) | Value::TwoTexts(_) | Value::Forever | Value::Moment(_) => {
            access::needs(caller, &every)
        }
    }
}

/// Whether there is a permission for this number or a higher one.
fn up_to(caller: Asker<'_>, node: &str, number: u32) -> Result<(), Message> {
    let one = |number: u32| format!("{node}.{number}");
    let most = caller.own().settings.limit.max_plots.max(number);
    if (number..=most).any(|number| access::may(caller, &one(number))) {
        return Ok(());
    }
    access::needs(caller, &one(number))
}
