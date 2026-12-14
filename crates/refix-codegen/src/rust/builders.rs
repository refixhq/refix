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
/// A builder asks for the required members in the dictionary's order, one stage for each. At the
/// last stage it takes the optional members in any order, and builds the message.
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

/// A message's builder: its type, the method that starts it, the setter of a required member at
/// each stage, and at the last the setters of the optional members and `build`.
fn emit_message_builder(
    message: dictionary::Message<'_>,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let name = message.name();
    let builder = builder_type_name(name);
    let (required, optional) = set_fields(message);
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
        let returned = format!("{builder}(self.0, PhantomData)");
        let setter = emit_required_setter(field, names, &returns, &returned, imports);
        items.push(format!("impl {builder}<{}> {{\n{setter}}}\n", stage[0]));
    }
    let mut last: Vec<String> = optional
        .iter()
        .map(|field| emit_optional_setter(field, names, imports))
        .collect();
    last.push(format!(
        "    /// Returns the message, or the first value that could not be written.\n    pub fn build(self) -> Result<{name}, WriteError> {{\n        self.0.finish().map({name}::from_raw)\n    }}\n"
    ));
    items.push(format!("impl {builder} {{\n{}}}\n", last.join("\n")));
    items.join("\n")
}

/// The fields of `message` that its builder has a setter for: the required ones, then the
/// optional ones, each in the dictionary's order.
///
/// A field that counts the bytes of a data field has none, as it is written with the data.
fn set_fields<'a>(message: dictionary::Message<'a>) -> (Vec<&'a Field>, Vec<&'a Field>) {
    let members: Vec<dictionary::Member<'a>> = message.members().collect();
    let lengths = length_tags(&members);
    let fields = members.iter().filter_map(|member| match member {
        dictionary::Member::Field { field, is_required }
            if !lengths.contains(&field.tag) && has_setter(field) =>
        {
            Some((*field, *is_required))
        }
        _ => None,
    });
    let (required, optional): (Vec<_>, Vec<_>) = fields.partition(|(_, is_required)| *is_required);
    let fields =
        |listed: Vec<(&'a Field, bool)>| listed.into_iter().map(|(field, _)| field).collect();
    (fields(required), fields(optional))
}

/// The required fields that the builder of `message` asks for, in the dictionary's order.
pub(super) fn staged_fields<'a>(message: dictionary::Message<'a>) -> Vec<&'a Field> {
    set_fields(message).0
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

/// The lifetime an optional setter names for a value that borrows.
const BORROWED: &str = "'a";

/// How the value of a setter borrows.
enum Borrow {
    /// It is a reference.
    Reference,
    /// Its type has a lifetime.
    Parameter,
}

/// The value a setter takes, and how the builder writes it.
struct Value {
    /// The type, without what it borrows for.
    type_name: String,
    /// How the type borrows, when it does.
    borrow: Option<Borrow>,
    /// The method of `MessageBuilder` that writes the value.
    method: &'static str,
    /// The tags that the method takes.
    tags: String,
    /// Whether the type is an enum, which is written as its value.
    is_enum: bool,
}

impl Value {
    /// The value of `field`, with its type imported.
    ///
    /// # Panics
    ///
    /// Panics when the field has no setter.
    fn of(field: &Field, names: &Names, imports: &mut Imports) -> Self {
        let plain = |type_name: &str, method| (type_name.to_owned(), None, method, false);
        let (type_name, borrow, method, is_enum) = match Conversion::of(field) {
            Conversion::Str => (
                "str".to_owned(),
                Some(Borrow::Reference),
                "write_str",
                false,
            ),
            Conversion::Int => plain("i64", "write_int"),
            Conversion::Uint => plain("u64", "write_uint"),
            Conversion::Bool => plain("bool", "write_bool"),
            Conversion::Decimal => plain(runtime_type("Decimal", imports), "write_decimal"),
            Conversion::Date => plain(runtime_type("Date", imports), "write_date"),
            Conversion::MonthYear => plain(runtime_type("MonthYear", imports), "write_month_year"),
            Conversion::Time => plain(runtime_type("Time", imports), "write_time"),
            Conversion::UtcTimestamp => {
                plain(runtime_type("UtcTimestamp", imports), "write_utc_timestamp")
            }
            Conversion::StrEnum => (
                enum_type(field, names, imports),
                Some(Borrow::Parameter),
                "write_str",
                true,
            ),
            Conversion::IntEnum => (enum_type(field, names, imports), None, "write_int", true),
            Conversion::Bytes | Conversion::Raw => {
                let method = match field.length_tag {
                    Some(_) => "write_data",
                    None => "write",
                };
                ("[u8]".to_owned(), Some(Borrow::Reference), method, false)
            }
            Conversion::MultipleValues | Conversion::MultipleStr => {
                panic!("a field of several values has no setter")
            }
        };
        imports.runtime.insert("Tag");
        let tag = field.tag;
        let tags = match field.length_tag {
            Some(length) => format!("Tag({length}), Tag({tag})"),
            None => format!("Tag({tag})"),
        };
        Self {
            type_name,
            borrow,
            method,
            tags,
            is_enum,
        }
    }

    /// The type, borrowing for `lifetime` when it borrows.
    fn typed(&self, lifetime: Option<&str>) -> String {
        let name = &self.type_name;
        match (&self.borrow, lifetime) {
            (None, _) => name.clone(),
            (Some(Borrow::Reference), None) => format!("&{name}"),
            (Some(Borrow::Reference), Some(lifetime)) => format!("&{lifetime} {name}"),
            (Some(Borrow::Parameter), None) => format!("{name}<'_>"),
            (Some(Borrow::Parameter), Some(lifetime)) => format!("{name}<{lifetime}>"),
        }
    }
}

/// The docs of the setter of `field`, which is named `name`.
fn setter_docs(field: &Field, name: &str) -> String {
    let summary = format!("The {} ({}) field.", code(&field.name), field.tag);
    member_docs(&summary, &field.name, name)
}

/// The setter of a required field, which writes it and gives `returned` as a `returns`.
fn emit_required_setter(
    field: &Field,
    names: &Names,
    returns: &str,
    returned: &str,
    imports: &mut Imports,
) -> String {
    let name = names.accessor(field);
    let value = Value::of(field, names, imports);
    let written = if value.is_enum {
        "value.value()"
    } else {
        "value"
    };
    format!(
        "{}    pub fn {name}(mut self, value: {}) -> {returns} {{\n        self.0.{}({}, {written});\n        {returned}\n    }}\n",
        setter_docs(field, name),
        value.typed(None),
        value.method,
        value.tags,
    )
}

/// The setter of an optional field, which takes the value or an `Option` of it.
fn emit_optional_setter(field: &Field, names: &Names, imports: &mut Imports) -> String {
    let name = names.accessor(field);
    let value = Value::of(field, names, imports);
    imports.runtime.insert("IntoOption");
    let lifetime = match value.borrow {
        Some(_) => format!("<{BORROWED}>"),
        None => String::new(),
    };
    let written = if value.is_enum {
        format!("value.into_option().map({}::value)", value.type_name)
    } else {
        "value".to_owned()
    };
    format!(
        "{}    pub fn {name}{lifetime}(mut self, value: impl IntoOption<{}>) -> Self {{\n        self.0.{}({}, {written});\n        self\n    }}\n",
        setter_docs(field, name),
        value.typed(Some(BORROWED)),
        value.method,
        value.tags,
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
fn runtime_type(name: &'static str, imports: &mut Imports) -> &'static str {
    imports.runtime.insert(name);
    name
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
      <field name="OrdType" required="N"/>
      <field name="PartyRole" required="N"/>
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
    <field number="40" name="OrdType" type="CHAR">
      <value enum="1" description="MARKET"/>
      <value enum="2" description="LIMIT"/>
    </field>
    <field number="452" name="PartyRole" type="INT">
      <value enum="1" description="EXECUTING_FIRM"/>
    </field>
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
            "    /// Returns the message, or the first value that could not be written.\n    pub fn build(self) -> Result<NewOrderSingle, WriteError> {\n"
        ));
    }

    #[test]
    fn an_optional_field_is_set_at_the_last_stage_from_a_value_or_an_option() {
        let code = code_of("NewOrderSingle");

        assert!(code.contains(
            "impl NewOrderSingleBuilder {\n    /// The `Account` (1) field.\n    #[doc(alias = \"Account\")]\n    pub fn account<'a>(mut self, value: impl IntoOption<&'a str>) -> Self {\n        self.0.write_str(Tag(1), value);\n        self\n    }\n\n"
        ));
    }

    #[test]
    fn an_optional_enum_is_written_as_its_value() {
        let code = code_of("OrderCancelRequest");

        assert!(code.contains(
            "    pub fn ord_type<'a>(mut self, value: impl IntoOption<OrdType<'a>>) -> Self {\n        self.0.write_str(Tag(40), value.into_option().map(OrdType::value));\n        self\n    }\n"
        ));
        assert!(code.contains(
            "    pub fn party_role(mut self, value: impl IntoOption<PartyRole>) -> Self {\n        self.0.write_int(Tag(452), value.into_option().map(PartyRole::value));\n        self\n    }\n"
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
            "use std::marker::PhantomData;\n\nuse refix_message::{Decimal, IntoOption, MessageBuilder, Tag, WriteError};\n\nuse super::super::NewOrderSingle;\nuse super::stages::{NeedsClOrdID, NeedsOrderQty, NeedsRawData, Ready};\n\n"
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
