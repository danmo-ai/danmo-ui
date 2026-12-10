//! Desktop shell components: inspector, preference forms and the command palette.

pub mod command_palette;
pub mod inspector;
pub mod prefs;
pub mod tool_card;

pub use command_palette::{CommandPalette, CommandPaletteState};
pub use inspector::{
    inspector_callout, inspector_empty, inspector_kv, inspector_list, inspector_section,
    inspector_stack, Inspector,
};
pub use prefs::{pref_row, PrefForm, PrefFormState, PrefPane};
pub use tool_card::{ToolCard, ToolCardResult, ToolStatus};
