use rikka_contact_sheet::MAX_SIDE;
use rikka_prompt::{Facts, listed};

use crate::framing::LONGEST;
use crate::ops;
use crate::vocabulary::{PROFILES, formats, names};

pub(crate) const SYSTEM: &str = include_str!("../../../prompts/system.md");

pub(crate) fn facts(facts: &mut Facts) -> rikka_prompt::Result<()> {
    facts.set("operations", ops::table());
    facts.set("profiles", listed(names(&PROFILES)));
    facts.set("formats", formats());
    facts.set("longest", LONGEST.to_string());
    facts.set("most_side", MAX_SIDE.to_string());
    Ok(())
}
