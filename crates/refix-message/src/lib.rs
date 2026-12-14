#![doc = include_str!("../README.md")]

mod builder;
mod dialect;
pub mod framing;
pub mod group;
mod interop;
mod into_option;
mod length_tags;
pub mod log;
mod message;
pub mod multiple_values;
mod outbound;
mod required;
pub mod stream;
mod tag;
#[cfg(test)]
mod test_utils;
mod tokenizer;
mod value;
mod writer;

pub use builder::{GroupBuilder, MessageBuilder};
pub use dialect::Dialect;
pub use group::{
    Group, GroupLayout, GroupTable, GroupTableError, Instances, KnownTags, LazyKnownTags,
    OwnedGroupTable,
};
pub use into_option::IntoOption;
pub use log::LogReader;
pub use message::{Field, RawMessage, Scope, Slot};
pub use multiple_values::MultipleValues;
pub use outbound::Outbound;
pub use required::Required;
pub use stream::MessageStream;
pub use tag::Tag;
pub use tokenizer::{TokenizeError, Tokenizer};
pub use value::{
    Date, Decimal, Invalid, MonthYear, OutOfRange, ReadError, Time, TimePrecision, UtcTimestamp,
};
pub use writer::{FieldWriter, SessionFields, WriteError, frame, frame_raw};
