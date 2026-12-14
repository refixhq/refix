use std::collections::BTreeSet;

use refix_dictionary::spec::Field;
use refix_dictionary::{Dictionary, Tag, dictionary};

use super::docs::{code, member_docs, plain};
use super::modules::{File, Uses, emit_use};
use super::names::Names;
use super::naming::{builder_type_name, stage_name};
use crate::conversion::Conversion;
use crate::namespace::Owner;

/// The module of the builders, which the root offers as it is.
pub(super) const BUILDERS: &str = "builders";

/// The stage of a builder that has every required member.
const READY: &str = "Ready";

/// The type that the file of the stages is named after.
const STAGES: &str = "Stages";

/// The files in `builders`: the builder of every message, then the stages they go through.
///
/// A builder asks for the required members in the dictionary's order, one stage for each, and
/// builds the message at the last stage.
pub(super) fn builder_files(dictionary: &Dictionary, names: &Names) -> Vec<File> {
    let mut required = BTreeSet::new();
    let mut files: Vec<File> = dictionary
        .messages()
        .map(|message| {
            let mut imports = Imports::default();
            let builder = emit_message_builder(message, names, &mut imports);
            let code = format!("{}\n{builder}", imports.emit());
            required.append(&mut imports.required);
            File {
                name: message.name().to_owned(),
                owner: Owner::Message(message.name().to_owned()),
                code,
                uses: defining(vec![builder_type_name(message.name())]),
            }
        })
        .collect();
    if !files.is_empty() {
        let stages = [READY.to_owned()]
            .into_iter()
            .chain(required.iter().map(|member| stage_name(member)))
            .collect();
        files.push(File {
            name: STAGES.to_owned(),
            owner: Owner::Generated,
            code: emit_stages(&required),
            uses: defining(stages),
        });
    }
    files
}

/// The uses of a file that defines `types` and imports for itself.
fn defining(types: Vec<String>) -> Uses {
    Uses {
        defined: types,
        ..Uses::default()
    }
}

/// What a builder's file names from elsewhere.
#[derive(Default)]
struct Imports {
    /// Names from `refix_message`.
    runtime: BTreeSet<&'static str>,
    /// The generated types, which the root offers.
    root: BTreeSet<String>,
    /// The required members whose stages the file names.
    required: BTreeSet<String>,
}

impl Imports {
    fn emit(&self) -> String {
        let runtime: Vec<&str> = self.runtime.iter().copied().collect();
        let root: Vec<&str> = self.root.iter().map(String::as_str).collect();
        let mut stages: Vec<String> = self
            .required
            .iter()
            .map(|member| stage_name(member))
            .collect();
        stages.push(READY.to_owned());
        let stages: Vec<&str> = stages.iter().map(String::as_str).collect();
        format!(
            "use std::marker::PhantomData;\n\n{}\n{}{}",
            emit_use("use", "refix_message", &runtime),
            emit_use("use", "super::super", &root),
            emit_use("use", "super::stages", &stages),
        )
    }
}

/// The marker type of every stage: [`READY`], then one for each of the `required` members.
fn emit_stages(required: &BTreeSet<String>) -> String {
    let ready = format!(
        "/// The stage of a builder that has every required member.\npub struct {READY};\n"
    );
    let waiting = required.iter().map(|member| {
        format!(
            "/// The stage of a builder that takes {} next.\npub struct {};\n",
            code(member),
            stage_name(member)
        )
    });
    [ready]
        .into_iter()
        .chain(waiting)
        .collect::<Vec<String>>()
        .join("\n")
}

/// A message's builder: its type, the method that starts it, a setter at each stage, and
/// `build` at the last.
fn emit_message_builder(
    message: dictionary::Message<'_>,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let name = message.name();
    let builder = builder_type_name(name);
    let required = staged_fields(message);
    let stages: Vec<String> = required
        .iter()
        .map(|field| stage_name(&field.name))
        .chain([READY.to_owned()])
        .collect();
    imports.runtime.extend(["MessageBuilder", "WriteError"]);
    imports.root.insert(name.to_owned());
    imports
        .required
        .extend(required.iter().map(|field| field.name.clone()));

    let mut items = vec![
        format!(
            "/// Builds the {} (35={}) message.\n///\n/// `Stage` is the required member it takes next.\npub struct {builder}<Stage = {READY}>(MessageBuilder, PhantomData<Stage>);\n",
            code(name),
            plain(message.msg_type()),
        ),
        format!(
            "impl {name} {{\n    /// Starts building the message.\n    pub fn builder() -> {} {{\n        {builder}(MessageBuilder::new(), PhantomData)\n    }}\n}}\n",
            staged(&builder, &stages[0]),
        ),
    ];
    for (field, stage) in required.iter().zip(stages.windows(2)) {
        let returns = staged(&builder, &stage[1]);
        let setter = emit_setter(
            field,
            names,
            &returns,
            &format!("{builder}(self.0, PhantomData)"),
            imports,
        );
        items.push(format!("impl {builder}<{}> {{\n{setter}}}\n", stage[0]));
    }
    items.push(format!(
        "impl {builder} {{\n    /// Returns the message, or the first value that could not be written.\n    pub fn build(self) -> Result<{name}, WriteError> {{\n        self.0.finish().map({name}::from_raw)\n    }}\n}}\n"
    ));
    items.join("\n")
}

/// The required fields that the builder of `message` asks for, in the dictionary's order.
///
/// A field that counts the bytes of a data field is not asked for, as it is written with the
/// data.
pub(super) fn staged_fields<'a>(message: dictionary::Message<'a>) -> Vec<&'a Field> {
    let members: Vec<dictionary::Member<'a>> = message.members().collect();
    let lengths = length_tags(&members);
    members
        .iter()
        .filter_map(|member| match member {
            dictionary::Member::Field {
                field,
                is_required: true,
            } if !lengths.contains(&field.tag) && has_setter(field) => Some(*field),
            _ => None,
        })
        .collect()
}

/// A builder's type at `stage`, which is left out at the last.
fn staged(builder: &str, stage: &str) -> String {
    if stage == READY {
        builder.to_owned()
    } else {
        format!("{builder}<{stage}>")
    }
}

/// The tags of the fields that count the bytes of a data field among `members`.
fn length_tags(members: &[dictionary::Member<'_>]) -> Vec<Tag> {
    members
        .iter()
        .filter_map(|member| match member {
            dictionary::Member::Field { field, .. } => field.length_tag,
            _ => None,
        })
        .collect()
}

/// The setter of a field, which writes it and gives `returned` as a `returns`.
fn emit_setter(
    field: &Field,
    names: &Names,
    returns: &str,
    returned: &str,
    imports: &mut Imports,
) -> String {
    let name = names.accessor(field);
    let tag = field.tag;
    let (value_type, write) = match Conversion::of(field) {
        Conversion::Str => ("&str".to_owned(), format!("write_str(Tag({tag}), value)")),
        Conversion::Int => ("i64".to_owned(), format!("write_int(Tag({tag}), value)")),
        Conversion::Uint => ("u64".to_owned(), format!("write_uint(Tag({tag}), value)")),
        Conversion::Bool => ("bool".to_owned(), format!("write_bool(Tag({tag}), value)")),
        Conversion::Decimal => (
            runtime_type("Decimal", imports),
            format!("write_decimal(Tag({tag}), value)"),
        ),
        Conversion::Date => (
            runtime_type("Date", imports),
            format!("write_date(Tag({tag}), value)"),
        ),
        Conversion::MonthYear => (
            runtime_type("MonthYear", imports),
            format!("write_month_year(Tag({tag}), value)"),
        ),
        Conversion::Time => (
            runtime_type("Time", imports),
            format!("write_time(Tag({tag}), value)"),
        ),
        Conversion::UtcTimestamp => (
            runtime_type("UtcTimestamp", imports),
            format!("write_utc_timestamp(Tag({tag}), value)"),
        ),
        Conversion::StrEnum => (
            format!("{}<'_>", enum_type(field, names, imports)),
            format!("write_str(Tag({tag}), value.value())"),
        ),
        Conversion::IntEnum => (
            enum_type(field, names, imports),
            format!("write_int(Tag({tag}), value.value())"),
        ),
        Conversion::Bytes | Conversion::Raw => match field.length_tag {
            Some(length) => (
                "&[u8]".to_owned(),
                format!("write_data(Tag({length}), Tag({tag}), value)"),
            ),
            None => ("&[u8]".to_owned(), format!("write(Tag({tag}), value)")),
        },
        Conversion::MultipleValues | Conversion::MultipleStr => return String::new(),
    };
    imports.runtime.insert("Tag");
    let summary = format!("The {} ({tag}) field.", code(&field.name));
    format!(
        "{}    pub fn {name}(mut self, value: {value_type}) -> {returns} {{\n        self.0.{write};\n        {returned}\n    }}\n",
        member_docs(&summary, &field.name, name)
    )
}

/// Whether a builder has a setter for `field`.
fn has_setter(field: &Field) -> bool {
    !matches!(
        Conversion::of(field),
        Conversion::MultipleValues | Conversion::MultipleStr
    )
}

/// A type of `refix_message` that a setter takes, imported.
fn runtime_type(name: &'static str, imports: &mut Imports) -> String {
    imports.runtime.insert(name);
    name.to_owned()
}

/// The enum of a field, imported.
fn enum_type(field: &Field, names: &Names, imports: &mut Imports) -> String {
    let name = names.enum_type(field);
    imports.root.insert(name.to_owned());
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use refix_dictionary::quickfix;

    use super::builder_files;
    use crate::rust::modules::File;
    use crate::rust::names::Names;

    const XML: &str = r#"<fix type="FIX" major="4" minor="4" servicepack="0">
  <header/>
  <messages>
    <message name="NewOrderSingle" msgtype="D" msgcat="app">
      <field name="ClOrdID" required="Y"/>
      <field name="Account" required="N"/>
      <field name="RawDataLength" required="Y"/>
      <field name="RawData" required="Y"/>
      <field name="OrderQty" required="Y"/>
    </message>
    <message name="OrderCancelRequest" msgtype="F" msgcat="app">
      <field name="ClOrdID" required="Y"/>
    </message>
  </messages>
  <trailer/>
  <components/>
  <fields>
    <field number="11" name="ClOrdID" type="STRING"/>
    <field number="1" name="Account" type="STRING"/>
    <field number="95" name="RawDataLength" type="LENGTH"/>
    <field number="96" name="RawData" type="DATA"/>
    <field number="38" name="OrderQty" type="QTY"/>
  </fields>
</fix>"#;

    fn files() -> Vec<File> {
        let dictionary = quickfix::parse(XML).unwrap().dictionary;
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();
        builder_files(&dictionary, &names)
    }

    fn code_of(name: &str) -> String {
        let files = files();
        let file = files.iter().find(|file| file.name == name);
        file.unwrap().code.clone()
    }

    #[test]
    fn a_required_field_is_set_at_its_stage_and_leads_to_the_next() {
        let code = code_of("NewOrderSingle");

        assert!(code.contains("    pub fn builder() -> NewOrderSingleBuilder<NeedsClOrdID> {\n"));
        assert!(code.contains(
            "impl NewOrderSingleBuilder<NeedsClOrdID> {\n    /// The `ClOrdID` (11) field.\n    #[doc(alias = \"ClOrdID\")]\n    pub fn cl_ord_id(mut self, value: &str) -> NewOrderSingleBuilder<NeedsRawData> {\n        self.0.write_str(Tag(11), value);\n        NewOrderSingleBuilder(self.0, PhantomData)\n    }\n}\n"
        ));
    }

    #[test]
    fn the_last_required_field_leads_to_the_stage_that_builds() {
        let code = code_of("NewOrderSingle");

        assert!(code.contains(
            "    pub fn order_qty(mut self, value: Decimal) -> NewOrderSingleBuilder {\n"
        ));
        assert!(code.contains(
            "impl NewOrderSingleBuilder {\n    /// Returns the message, or the first value that could not be written.\n    pub fn build(self) -> Result<NewOrderSingle, WriteError> {\n"
        ));
    }

    #[test]
    fn a_data_field_is_written_with_its_length_which_has_no_stage() {
        let code = code_of("NewOrderSingle");

        assert!(code.contains(
            "    pub fn raw_data(mut self, value: &[u8]) -> NewOrderSingleBuilder<NeedsOrderQty> {\n        self.0.write_data(Tag(95), Tag(96), value);\n"
        ));
        assert!(!code.contains("NeedsRawDataLength"));
    }

    #[test]
    fn a_builder_imports_what_it_names() {
        let code = code_of("NewOrderSingle");

        assert!(code.starts_with(
            "use std::marker::PhantomData;\n\nuse refix_message::{Decimal, MessageBuilder, Tag, WriteError};\n\nuse super::super::NewOrderSingle;\nuse super::stages::{NeedsClOrdID, NeedsOrderQty, NeedsRawData, Ready};\n\n"
        ));
    }

    #[test]
    fn the_stages_are_defined_once_for_every_builder() {
        let files = files();
        let stages = files.last().unwrap();

        assert_eq!(
            stages.uses.defined,
            ["Ready", "NeedsClOrdID", "NeedsOrderQty", "NeedsRawData"]
        );
        assert!(stages.code.starts_with(
            "/// The stage of a builder that has every required member.\npub struct Ready;\n\n/// The stage of a builder that takes `ClOrdID` next.\npub struct NeedsClOrdID;\n"
        ));
    }

    #[test]
    fn a_dictionary_without_messages_has_no_builders() {
        let xml = r#"<fix type="FIX" major="4" minor="4" servicepack="0">
  <header/><messages/><trailer/><components/><fields/>
</fix>"#;
        let dictionary = quickfix::parse(xml).unwrap().dictionary;
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();

        assert!(builder_files(&dictionary, &names).is_empty());
    }
}
