//! Form inputs: fields, text inputs, checkboxes, switches and selects.

mod checkbox;
mod field;
mod inline;
mod select;
mod switch;
mod text_input;

pub use checkbox::Checkbox;
pub use field::Field;
pub use inline::InlineInput;
pub use select::Select;
pub use switch::Switch;
pub use text_input::{TextArea, TextInput};
