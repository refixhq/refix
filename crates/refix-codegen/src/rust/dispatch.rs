use refix_dictionary::Dictionary;

/// The `Message` enum, which reads a raw message as the message its MsgType
/// names. A dictionary without messages has none.
pub(super) fn emit_dispatch(dictionary: &Dictionary) -> Option<String> {
    let names: Vec<&str> = dictionary
        .messages()
        .map(|message| message.name())
        .collect();
    if names.is_empty() {
        return None;
    }
    let variants: String = names
        .iter()
        .map(|name| format!("    {name}({name}),\n"))
        .collect();
    let arms: String = names
        .iter()
        .map(|name| {
            format!(
                "            Ok(Some({name}::MSG_TYPE)) => Self::{name}({name}::from_raw(raw)),\n"
            )
        })
        .collect();
    let printing_arms = |printer: &str| -> String {
        names
            .iter()
            .map(|name| {
                format!(
                    "            Self::{name}(message) => std::fmt::{printer}::fmt(message, f),\n"
                )
            })
            .collect()
    };
    let msg_type_arms: String = names
        .iter()
        .map(|name| format!("            Message::{name}(_) => {name}::MSG_TYPE,\n"))
        .collect();
    let fields_arms: String = names
        .iter()
        .map(|name| format!("            Message::{name}(message) => message.raw(),\n"))
        .collect();
    let debug_arms = printing_arms("Debug");
    let display_arms = printing_arms("Display");
    Some(format!(
        "/// A message read as the type its MsgType names.\npub enum Message {{\n{variants}    Unrecognized(RawMessage),\n}}\n\nimpl Message {{\n    pub fn from_raw(raw: RawMessage) -> Self {{\n        match raw.get_str(Tag::MSG_TYPE) {{\n{arms}            _ => Self::Unrecognized(raw),\n        }}\n    }}\n}}\n\nimpl std::fmt::Debug for Message {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        match self {{\n{debug_arms}            Self::Unrecognized(raw) => write!(f, \"Unrecognized({{raw}})\"),\n        }}\n    }}\n}}\n\nimpl std::fmt::Display for Message {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        match self {{\n{display_arms}            Self::Unrecognized(raw) => std::fmt::Display::fmt(raw, f),\n        }}\n    }}\n}}\n\nimpl<'a> refix_message::Outbound<'a> for &'a Message {{\n    fn msg_type(&self) -> &'a str {{\n        match *self {{\n{msg_type_arms}            Message::Unrecognized(raw) => raw.get_str(Tag::MSG_TYPE).ok().flatten().unwrap_or(\"\"),\n        }}\n    }}\n\n    fn fields(self) -> std::borrow::Cow<'a, RawMessage> {{\n        std::borrow::Cow::Borrowed(match self {{\n{fields_arms}            Message::Unrecognized(raw) => raw,\n        }})\n    }}\n}}\n"
    ))
}
