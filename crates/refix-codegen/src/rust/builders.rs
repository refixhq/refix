use std::collections::BTreeSet;

use refix_dictionary::spec::Field;
use refix_dictionary::{Dictionary, MemberContext, dictionary};

use super::docs::{code, member_docs, plain};
use super::groups::{instance_groups, shared_groups};
use super::layout::{MAX_WIDTH, indent, slice};
use super::messages::message_groups;
use super::modules::{File, Uses, emit_use};
use super::names::Names;
use super::naming::{builder_type_name, instances_builder_type_name, stage_name};
use super::views::section_groups;
use crate::components::components;
use crate::conversion::Conversion;
use crate::envelope::Section;
use crate::flat;
use crate::groups::{declared_groups, instance_context, member_tags};
use crate::members::members_given_by_application;
use crate::namespace::Owner;
use crate::naming::group_member_name;

/// The module of the builders, which the root offers as it is.
pub(super) const BUILDERS: &str = "builders";

/// The stage of a builder that has every required member.
const READY: &str = "Ready";

/// The type that the file of the stages is named after.
const STAGES: &str = "Stages";

/// The files in `builders`: the builders of every group that a component declares, of every
/// component, of the header and of every message, then the stages they go through.
///
/// The builders of a group that the header or a message declares follow the builder of what
/// declares it.
pub(super) fn builder_files(dictionary: &Dictionary, names: &Names) -> Vec<File> {
    let starters = starters(dictionary);
    let mut required = BTreeSet::new();
    let mut files = Vec::new();
    for group in shared_groups(dictionary) {
        let mut imports = Imports::default();
        let builders = emit_group_builders(group, names, &mut imports);
        let name = names.group_type(group);
        let owner = Owner::Group(instance_context(group));
        let types = group_builder_types(group, names);
        files.push(builder_file(name, owner, types, &builders, &imports));
        required.append(&mut imports.required);
    }
    for component in components(dictionary) {
        let name = component.name();
        let mut imports = Imports::default();
        let starts_instance = starters.contains(name);
        let builder = emit_component_builder(component, starts_instance, names, &mut imports);
        let owner = Owner::Component(name.to_owned());
        let types = vec![builder_type_name(name)];
        files.push(builder_file(name, owner, types, &builder, &imports));
        required.append(&mut imports.required);
    }
    let header = settable_members(dictionary.header());
    if !header.is_empty() {
        let name = Section::Header.type_name();
        let mut imports = Imports::default();
        let builder = emit_header_builder(&header, dictionary, names, &mut imports);
        let groups = section_groups(Section::Header, dictionary).into_iter();
        let mut types = vec![builder_type_name(name)];
        types.extend(groups.flat_map(|group| group_builder_types(group, names)));
        files.push(builder_file(
            name,
            Owner::Generated,
            types,
            &builder,
            &imports,
        ));
        required.append(&mut imports.required);
    }
    for message in dictionary.messages() {
        let name = message.name();
        let mut imports = Imports::default();
        let builder = emit_message_builder(message, !header.is_empty(), names, &mut imports);
        let owner = Owner::Message(name.to_owned());
        let mut types = vec![builder_type_name(name)];
        types.extend(message_groups(message).flat_map(|group| group_builder_types(group, names)));
        files.push(builder_file(name, owner, types, &builder, &imports));
        required.append(&mut imports.required);
    }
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

/// The types that the builders of `dictionary` define, with what each is named after.
///
/// A stage is one type for every builder that takes a member of its name, so it is listed once,
/// after the first of those members.
pub(super) fn builder_types(dictionary: &Dictionary, names: &Names) -> Vec<(String, Owner)> {
    let starters = starters(dictionary);
    let mut types = Types::default();
    for group in shared_groups(dictionary) {
        types.add_group(group, names);
    }
    for component in components(dictionary) {
        let owner = Owner::Component(component.name().to_owned());
        types.add(builder_type_name(component.name()), owner);
        if starters.contains(component.name()) {
            let member = dictionary::Member::Component(component);
            types.add_stage(find_delimiter_member(SettableMember(member)));
        }
        types.add_stages(component.members());
    }
    if !settable_members(dictionary.header()).is_empty() {
        types.add(
            builder_type_name(Section::Header.type_name()),
            Owner::Generated,
        );
        for group in section_groups(Section::Header, dictionary) {
            types.add_group(group, names);
        }
    }
    for message in dictionary.messages() {
        let owner = Owner::Message(message.name().to_owned());
        types.add(builder_type_name(message.name()), owner);
        types.add_stages(message.members());
        for group in message_groups(message) {
            types.add_group(group, names);
        }
    }
    types.named
}

/// The types that builders define, as they are found.
#[derive(Default)]
struct Types {
    /// Each type, with what it is named after.
    named: Vec<(String, Owner)>,
    /// The stages among them.
    stages: BTreeSet<String>,
}

impl Types {
    fn add(&mut self, name: String, owner: Owner) {
        self.named.push((name, owner));
    }

    /// Adds the stage of `member`, unless it is there.
    fn add_stage(&mut self, member: SettableMember<'_>) {
        let stage = stage_name(member.name());
        if self.stages.insert(stage.clone()) {
            self.add(stage, member.owner());
        }
    }

    /// Adds the stages of the required ones among `members`.
    fn add_stages<'a>(&mut self, members: impl Iterator<Item = dictionary::Member<'a>>) {
        for member in split_into_required_and_optional(members).0 {
            self.add_stage(member);
        }
    }

    /// Adds the builders of `group` and of the groups that its instances declare.
    fn add_group(&mut self, group: dictionary::Group<'_>, names: &Names) {
        let instance = names.group_type(group);
        let owner = || Owner::Group(instance_context(group));
        self.add(instances_builder_type_name(instance), owner());
        self.add(builder_type_name(instance), owner());
        self.add_stages(group.members());
        for nested in instance_groups(group) {
            self.add_group(nested, names);
        }
    }
}

/// The builders that the file of `group` defines: its own, then those of the groups that its
/// instances declare.
fn group_builder_types(group: dictionary::Group<'_>, names: &Names) -> Vec<String> {
    let instance = names.group_type(group);
    let mut types = vec![
        instances_builder_type_name(instance),
        builder_type_name(instance),
    ];
    types.extend(instance_groups(group).flat_map(|nested| group_builder_types(nested, names)));
    types
}

/// The file named `name` that defines the builders `types`, which is the code of `builders`
/// after its `imports`.
fn builder_file(
    name: &str,
    owner: Owner,
    types: Vec<String>,
    builders: &str,
    imports: &Imports,
) -> File {
    File {
        name: name.to_owned(),
        owner,
        code: format!("{}\n{builders}", imports.emit()),
        uses: defining(types),
    }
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
    /// The builders from other files that the file's setters take.
    builders: BTreeSet<String>,
    /// The required members whose stages the file names.
    required: BTreeSet<String>,
    /// Whether the file defines a builder that goes through stages.
    is_staged: bool,
}

impl Imports {
    fn emit(&self) -> String {
        let runtime: Vec<&str> = self.runtime.iter().copied().collect();
        let root: Vec<&str> = self.root.iter().map(String::as_str).collect();
        let builders: Vec<&str> = self.builders.iter().map(String::as_str).collect();
        let mut stages: Vec<String> = self
            .required
            .iter()
            .map(|member| stage_name(member))
            .collect();
        let mut marker = String::new();
        if self.is_staged {
            stages.push(READY.to_owned());
            marker.push_str("use std::marker::PhantomData;\n");
        }
        let stages: Vec<&str> = stages.iter().map(String::as_str).collect();
        let generated = format!(
            "{}{}{}",
            emit_use("use", "super::super", &root),
            emit_use("use", "super", &builders),
            emit_use("use", "super::stages", &stages),
        );
        [
            marker,
            emit_use("use", "refix_message", &runtime),
            generated,
        ]
        .into_iter()
        .filter(|block| !block.is_empty())
        .collect::<Vec<String>>()
        .join("\n")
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

/// A builder's type, and how its setters reach the fields being written.
struct Builder {
    /// The name of the type.
    name: String,
    /// Whether it borrows the builder of the message it writes into, as that of a component or
    /// of a group instance does.
    borrows: bool,
}

impl Builder {
    /// The builder of the message named `message`.
    fn of_message(message: &str) -> Self {
        Self {
            name: builder_type_name(message),
            borrows: false,
        }
    }

    /// The builder of the component, group instance or header named `part`.
    fn of_part(part: &str) -> Self {
        Self {
            name: builder_type_name(part),
            borrows: true,
        }
    }

    /// The type at `stage`, which is left out at the last, borrowing for `lifetime` when it
    /// borrows.
    fn at(&self, stage: &str, lifetime: &str) -> String {
        let mut arguments = Vec::new();
        if self.borrows {
            arguments.push(lifetime);
        }
        if stage != READY {
            arguments.push(stage);
        }
        if arguments.is_empty() {
            self.name.clone()
        } else {
            format!("{}<{}>", self.name, arguments.join(", "))
        }
    }

    /// The start of the impl that holds the setters at `stage`.
    ///
    /// The lifetime is named only where a setter returns the builder at another stage, as the
    /// setter of an optional value names its own.
    fn impl_at(&self, stage: &str) -> String {
        if self.borrows && stage != READY {
            format!("impl<{BORROWED}> {}", self.at(stage, BORROWED))
        } else {
            format!("impl {}", self.at(stage, "'_"))
        }
    }

    /// How a setter takes the builder.
    fn receiver(&self) -> &'static str {
        if self.borrows { "self" } else { "mut self" }
    }

    /// The builder of the message, as a setter lends it to the builder of a component or group.
    fn lent(&self) -> &'static str {
        if self.borrows {
            "&mut *self.0"
        } else {
            "&mut self.0"
        }
    }
}

/// A member that a builder has a setter for.
#[derive(Clone, Copy)]
struct SettableMember<'a>(dictionary::Member<'a>);

impl<'a> SettableMember<'a> {
    /// The name of the member, which its stage is named after.
    fn name(self) -> &'a str {
        match self.0 {
            dictionary::Member::Field { field, .. } => &field.name,
            dictionary::Member::Component(component) => component.name(),
            dictionary::Member::Group(group) => group_member_name(group),
        }
    }

    fn owner(self) -> Owner {
        match self.0 {
            dictionary::Member::Field { field, .. } => Owner::Field(field.name.clone()),
            dictionary::Member::Component(component) => {
                Owner::Component(component.name().to_owned())
            }
            dictionary::Member::Group(group) => Owner::Group(instance_context(group)),
        }
    }

    /// Whether the member is required, which makes it a stage of the builder.
    fn is_required(self) -> bool {
        match self.0 {
            dictionary::Member::Field { is_required, .. } => is_required,
            dictionary::Member::Component(component) => component.is_required(),
            dictionary::Member::Group(group) => group.is_required(),
        }
    }
}

/// The members among `members` that a builder has a setter for, in the dictionary's order.
///
/// They are the members that an application gives.
fn settable_members<'a>(
    members: impl Iterator<Item = dictionary::Member<'a>>,
) -> Vec<SettableMember<'a>> {
    let given = members_given_by_application(members).into_iter();
    given.map(SettableMember).collect()
}

/// The members among `members` that a builder has a setter for: the required ones, then the
/// optional ones.
fn split_into_required_and_optional<'a>(
    members: impl Iterator<Item = dictionary::Member<'a>>,
) -> (Vec<SettableMember<'a>>, Vec<SettableMember<'a>>) {
    let members = settable_members(members).into_iter();
    members.partition(|member| member.is_required())
}

/// The first of `members` that a builder has a setter for.
fn first_settable_member<'a>(
    members: impl Iterator<Item = dictionary::Member<'a>>,
) -> Option<SettableMember<'a>> {
    settable_members(members).into_iter().next()
}

/// The member whose setter writes the delimiter of a group instance that starts with `member`.
///
/// That is `member` itself, unless it is a component. A component passes the question on to
/// its first member with a setter.
fn find_delimiter_member(member: SettableMember<'_>) -> SettableMember<'_> {
    let dictionary::Member::Component(component) = member.0 else {
        return member;
    };
    match first_settable_member(component.members()) {
        Some(first) => find_delimiter_member(first),
        None => member,
    }
}

/// The components that start a group instance: each is in first position in an instance, or in
/// a component that starts one.
fn starters(dictionary: &Dictionary) -> BTreeSet<&str> {
    let mut starters = BTreeSet::new();
    for group in declared_groups(dictionary) {
        let mut first = first_settable_member(group.members());
        while let Some(SettableMember(dictionary::Member::Component(component))) = first {
            starters.insert(component.name());
            first = first_settable_member(component.members());
        }
    }
    starters
}

/// The stage that a builder with the `required` members starts at.
fn first_stage(required: &[SettableMember<'_>]) -> String {
    match required.first() {
        Some(member) => stage_name(member.name()),
        None => READY.to_owned(),
    }
}

/// A message's builder: its type, the method that starts it, its setters, and `build` at the
/// last stage.
///
/// One that `takes_header` has the setter of the header at the stage it starts at.
fn emit_message_builder(
    message: dictionary::Message<'_>,
    takes_header: bool,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let name = message.name();
    let builder = Builder::of_message(name);
    let type_name = &builder.name;
    let (required, optional) = split_into_required_and_optional(message.members());
    imports.runtime.extend(["MessageBuilder", "WriteError"]);
    imports.root.insert(name.to_owned());
    imports.is_staged = true;

    let mut items = vec![
        format!(
            "/// Builds the {} (35={}) message.\n///\n/// `Stage` is the required member it takes next.\npub struct {type_name}<Stage = {READY}>(MessageBuilder, PhantomData<Stage>);\n",
            code(name),
            plain(message.msg_type()),
        ),
        format!(
            "impl {name} {{\n    /// Starts building the message.\n    pub fn builder() -> {} {{\n        {type_name}(MessageBuilder::new(), PhantomData)\n    }}\n}}\n",
            builder.at(&first_stage(&required), BORROWED),
        ),
    ];
    if takes_header {
        let first = first_stage(&required);
        items.push(emit_header_setter(&builder, &first, imports));
    }
    let build = format!(
        "    /// Returns the message, or the first field or group that could not be written.\n    pub fn build(self) -> Result<{name}, WriteError> {{\n        self.0.finish().map({name})\n    }}\n"
    );
    items.extend(emit_setters(
        &builder,
        &required,
        &optional,
        Some(build),
        None,
        names,
        imports,
    ));
    items.extend(message_groups(message).map(|group| emit_group_builders(group, names, imports)));
    items.join("\n")
}

/// The impl of the header's setter, at the stage `first` that the `builder` of a message starts at.
fn emit_header_setter(builder: &Builder, first: &str, imports: &mut Imports) -> String {
    let name = Section::Header.member_name();
    let header = builder_type_name(Section::Header.type_name());
    imports.builders.insert(header.clone());
    format!(
        "{} {{\n    /// The header fields that an application gives, which `fields` sets.\n    ///\n    /// A message holds them before its other fields, so they are set before any other member.\n    pub fn {name}(\n        {},\n        fields: impl FnOnce({header}<'_>) -> {header}<'_>,\n    ) -> Self {{\n        fields({header}({}));\n        self\n    }}\n}}\n",
        builder.impl_at(first),
        builder.receiver(),
        builder.lent(),
    )
}

/// A component's builder: its type, which the builders beside it start, and its setters.
///
/// One that `starts_instance` can take its first member before the others.
fn emit_component_builder(
    component: dictionary::Component<'_>,
    starts_instance: bool,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let name = component.name();
    let builder = Builder::of_part(name);
    let (required, optional) = split_into_required_and_optional(component.members());
    imports.runtime.insert("MessageBuilder");
    imports.is_staged = true;

    let mut items = vec![format!(
        "/// Writes the {} component into the message being built.\n///\n/// `Stage` is the required member it takes next.\npub struct {}<{BORROWED}, Stage = {READY}>(\n    pub(super) &{BORROWED} mut MessageBuilder,\n    pub(super) PhantomData<Stage>,\n);\n",
        code(name),
        builder.name,
    )];
    items.push(emit_copy(
        &builder,
        name,
        component.members(),
        names,
        imports,
    ));
    if starts_instance {
        items.extend(emit_instance_start(
            component, &builder, &required, names, imports,
        ));
    }
    items.extend(emit_setters(
        &builder, &required, &optional, None, None, names, imports,
    ));
    items.join("\n")
}

/// The impl of the stage at which the builder of a `component` that starts a group instance
/// takes its first member, which leads to the stages of its `required` members.
///
/// A component whose first member is a required field has none, as it starts at the stage of
/// that field wherever it is.
fn emit_instance_start(
    component: dictionary::Component<'_>,
    builder: &Builder,
    required: &[SettableMember<'_>],
    names: &Names,
    imports: &mut Imports,
) -> Option<String> {
    let first = first_settable_member(component.members())?;
    let is_field = matches!(first.0, dictionary::Member::Field { .. });
    if first.is_required() && is_field {
        return None;
    }
    let start = find_delimiter_member(first).name();
    // A required first member is the first of `required`, and the stages of the rest follow.
    let next = first_stage(&required[usize::from(first.is_required())..]);
    let setter = emit_setter(first, builder, Some(&next), Some(start), names, imports);
    imports.required.insert(start.to_owned());
    Some(format!(
        "{} {{\n{setter}}}\n",
        builder.impl_at(&stage_name(start))
    ))
}

/// The header's builder: its type and the setters of `members`.
///
/// No member is a stage, even a required one, as a session may write it from its configuration.
fn emit_header_builder(
    members: &[SettableMember<'_>],
    dictionary: &Dictionary,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let builder = Builder::of_part(Section::Header.type_name());
    imports.runtime.insert("MessageBuilder");

    let mut items = vec![format!(
        "/// Writes the header fields that an application gives into the message being built.\n///\n/// It has no setter for a field that framing or a session writes.\npub struct {}<{BORROWED}>(pub(super) &{BORROWED} mut MessageBuilder);\n",
        builder.name,
    )];
    items.extend(emit_setters(
        &builder,
        &[],
        members,
        Some(emit_header_copy(dictionary, names, imports)),
        None,
        names,
        imports,
    ));
    let groups = section_groups(Section::Header, dictionary).into_iter();
    items.extend(groups.map(|group| emit_group_builders(group, names, imports)));
    items.join("\n")
}

/// The builders of a group.
fn emit_group_builders(
    group: dictionary::Group<'_>,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let instance = names.group_type(group);
    let instances = instances_builder_type_name(instance);
    let builder = Builder::of_part(instance);
    let (required, optional) = split_into_required_and_optional(group.members());
    // An instance that starts with a component starts with what the component starts with.
    let start = match required.first() {
        Some(&first @ SettableMember(dictionary::Member::Component(_))) => {
            Some(find_delimiter_member(first).name())
        }
        _ => None,
    };
    let started = builder.at(&first_stage(&required), "'_");
    let ready = builder.at(READY, "'_");
    let begun = format!("{}(self.0.begin_instance(), PhantomData)", builder.name);
    let count_field = group.count_field();
    let group_docs = format!(
        "the {} ({}) group",
        code(&count_field.name),
        count_field.tag
    );
    let tags: Vec<String> = member_tags(group)
        .iter()
        .map(|tag| format!("Tag({tag})"))
        .collect();
    let order = slice("const ORDER: &'static [Tag] = ", &tags, ";", MAX_WIDTH - 4);
    imports
        .runtime
        .extend(["GroupBuilder", "MessageBuilder", "Tag"]);
    imports.is_staged = true;

    let mut items = vec![
        format!(
            "/// Adds the instances of {group_docs} to the message being built.\npub struct {instances}<{BORROWED}>(pub(super) GroupBuilder<{BORROWED}>);\n"
        ),
        format!(
            "impl<{BORROWED}> {instances}<{BORROWED}> {{\n    /// The tags of an instance, in the order of the dictionary.\n{}\n    /// Starts the group in the message being built.\n    pub(super) fn begin(builder: &{BORROWED} mut MessageBuilder) -> Self {{\n        Self(builder.begin_group(Tag({}), Self::ORDER))\n    }}\n\n    /// Adds an instance, whose members `fields` sets.\n    pub fn instance(\n        mut self,\n        fields: impl FnOnce({started}) -> {ready},\n    ) -> Self {{\n        fields({begun});\n        self\n    }}\n\n    /// Adds an instance for each of the `items`, whose members `fields` sets from the item.\n    pub fn instances<T>(\n        mut self,\n        items: impl IntoIterator<Item = T>,\n        mut fields: impl FnMut({started}, T) -> {ready},\n    ) -> Self {{\n        for item in items {{\n            fields({begun}, item);\n        }}\n        self\n    }}\n}}\n",
            indent(&order, 1),
            count_field.tag,
        ),
        format!(
            "/// Writes an instance of {group_docs} into the message being built.\n///\n/// `Stage` is the required member it takes next.\npub struct {}<{BORROWED}, Stage = {READY}>(\n    pub(super) &{BORROWED} mut MessageBuilder,\n    pub(super) PhantomData<Stage>,\n);\n",
            builder.name,
        ),
        emit_copy(&builder, instance, group.members(), names, imports),
    ];
    items.extend(emit_setters(
        &builder, &required, &optional, None, start, names, imports,
    ));
    items.extend(instance_groups(group).map(|nested| emit_group_builders(nested, names, imports)));
    items.join("\n")
}

/// The impl that copies the component or group instance named `part`, at every stage.
///
/// The stage that the builder of a component starts at depends on what holds the component.
fn emit_copy<'a>(
    builder: &Builder,
    part: &str,
    members: impl Iterator<Item = dictionary::Member<'a>>,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let name = &builder.name;
    let ready = builder.at(READY, BORROWED);
    let copy = emit_copy_call(part, members, names, imports);
    format!(
        "impl<{BORROWED}, Stage> {name}<{BORROWED}, Stage> {{\n    /// Copies the fields of `source`.\n    pub fn copy_from(self, source: {part}<'_>) -> {ready} {{\n{copy}        {name}(self.0, PhantomData)\n    }}\n}}\n"
    )
}

/// The method that copies the header.
fn emit_header_copy(dictionary: &Dictionary, names: &Names, imports: &mut Imports) -> String {
    let header = Section::Header.type_name();
    let copy = emit_copy_call(header, dictionary.header(), names, imports);
    format!(
        "    /// Copies the fields of `source` that an application gives.\n    pub fn copy_from(self, source: {header}<'_>) -> Self {{\n{copy}        self\n    }}\n"
    )
}

/// The call that copies the part named `part`, whose members are `members`.
fn emit_copy_call<'a>(
    part: &str,
    members: impl Iterator<Item = dictionary::Member<'a>>,
    names: &Names,
    imports: &mut Imports,
) -> String {
    imports.root.insert(part.to_owned());
    let mut group_tables = Vec::new();
    for member in flat::members(members) {
        if let flat::Member::Group(group) = member {
            let group_type = names.group_type(group);
            imports.root.insert(group_type.to_owned());
            group_tables.push(format!("{group_type}::TABLE"));
        }
    }
    let head = format!("self.0.copy_known(source.raw(), &{part}::known_tags().get(), ");
    indent(&slice(&head, &group_tables, ");", MAX_WIDTH - 8), 2)
}

/// The impls of a builder's setters: that of a `required` member at each stage, then those of
/// the `optional` members at the last, where `last` follows them.
///
/// `start` is the member that a group instance starts with, for the builder of an instance
/// whose first member is a component.
fn emit_setters(
    builder: &Builder,
    required: &[SettableMember<'_>],
    optional: &[SettableMember<'_>],
    last: Option<String>,
    start: Option<&str>,
    names: &Names,
    imports: &mut Imports,
) -> Vec<String> {
    let stages: Vec<String> = required
        .iter()
        .map(|member| stage_name(member.name()))
        .chain([READY.to_owned()])
        .collect();
    imports
        .required
        .extend(required.iter().map(|member| member.name().to_owned()));
    let mut impls = Vec::new();
    for (index, (member, stage)) in required.iter().zip(stages.windows(2)).enumerate() {
        let start = start.filter(|_| index == 0);
        let setter = emit_setter(*member, builder, Some(&stage[1]), start, names, imports);
        impls.push(format!("{} {{\n{setter}}}\n", builder.impl_at(&stage[0])));
    }
    let mut setters: Vec<String> = optional
        .iter()
        .map(|member| emit_setter(*member, builder, None, None, names, imports))
        .collect();
    setters.extend(last);
    if !setters.is_empty() {
        let setters = setters.join("\n");
        impls.push(format!("{} {{\n{setters}}}\n", builder.impl_at(READY)));
    }
    impls
}

/// The lifetime an optional setter names for a value that borrows.
const BORROWED: &str = "'a";

/// The form that the type of a setter's parameter has in its signature.
enum ParameterType {
    /// The type itself, such as `i64`.
    Plain,
    /// A reference to the type, such as `&'a str`.
    Reference,
    /// Anything that converts to the type, as in `impl Into<Decimal>`.
    Into,
    /// An enum of integers, which has no lifetime.
    IntEnum,
    /// An enum of texts, which has one, such as `Side<'a>`.
    TextEnum,
}

/// What a setter takes, and how the builder writes it.
struct Value {
    /// The type of a value, without what it borrows for.
    type_name: String,
    parameter_type: ParameterType,
    /// Whether the setter takes a slice of values, as that of a multiple-value field does.
    is_multiple: bool,
    /// The method of `MessageBuilder` that writes the value.
    method: &'static str,
    /// The tags that the method takes.
    tags: String,
}

impl Value {
    /// What the setter of `field` takes, with its type imported.
    fn of(field: &Field, names: &Names, imports: &mut Imports) -> Self {
        use ParameterType::{IntEnum, Into, Plain, Reference, TextEnum};
        let conversion = Conversion::of(field);
        let (parameter_type, type_name, method) = match conversion {
            Conversion::Str => (Reference, "str", "write_str"),
            Conversion::Int => (Plain, "i64", "write_int"),
            Conversion::Uint => (Plain, "u64", "write_uint"),
            Conversion::Bool => (Plain, "bool", "write_bool"),
            Conversion::Decimal => (Into, runtime_type("Decimal", imports), "write_decimal"),
            Conversion::Date => (Plain, runtime_type("Date", imports), "write_date"),
            Conversion::MonthYear => (
                Plain,
                runtime_type("MonthYear", imports),
                "write_month_year",
            ),
            Conversion::Time => (Plain, runtime_type("Time", imports), "write_time"),
            Conversion::UtcTimestamp => (
                Plain,
                runtime_type("UtcTimestamp", imports),
                "write_utc_timestamp",
            ),
            Conversion::StrEnum => (TextEnum, enum_type(field, names, imports), "write_str"),
            Conversion::IntEnum => (IntEnum, enum_type(field, names, imports), "write_int"),
            Conversion::Bytes | Conversion::Raw => {
                let method = match field.length_tag {
                    Some(_) => "write_data",
                    None => "write",
                };
                (Reference, "[u8]", method)
            }
            Conversion::MultipleValues => (
                TextEnum,
                enum_type(field, names, imports),
                "write_multiple_values",
            ),
            Conversion::MultipleStr => (Reference, "str", "write_multiple_values"),
        };
        imports.runtime.insert("Tag");
        let tag = field.tag;
        let tags = match field.length_tag {
            Some(length) => format!("Tag({length}), Tag({tag})"),
            None => format!("Tag({tag})"),
        };
        Self {
            type_name: type_name.to_owned(),
            parameter_type,
            is_multiple: matches!(
                conversion,
                Conversion::MultipleValues | Conversion::MultipleStr
            ),
            method,
            tags,
        }
    }

    /// The type the setter takes, borrowing for `lifetime` when it borrows.
    fn typed(&self, lifetime: Option<&str>) -> String {
        let name = &self.type_name;
        let reference = lifetime.map_or_else(|| "&".to_owned(), |lifetime| format!("&{lifetime} "));
        let one = match self.parameter_type {
            ParameterType::Plain | ParameterType::Into | ParameterType::IntEnum => name.clone(),
            ParameterType::Reference => format!("{reference}{name}"),
            ParameterType::TextEnum => format!("{name}<{}>", lifetime.unwrap_or("'_")),
        };
        if self.is_multiple {
            format!("{reference}[{one}]")
        } else {
            one
        }
    }

    /// The type that the setter of a required member takes.
    fn required_type(&self) -> String {
        let typed = self.typed(None);
        match self.parameter_type {
            ParameterType::Into => format!("impl Into<{typed}>"),
            _ => typed,
        }
    }

    /// Whether the type the setter takes borrows.
    fn borrows(&self) -> bool {
        self.is_multiple
            || matches!(
                self.parameter_type,
                ParameterType::Reference | ParameterType::TextEnum
            )
    }

    /// The name of the setter's parameter.
    fn parameter(&self) -> &'static str {
        if self.is_multiple { "values" } else { "value" }
    }

    /// What the setter hands to the method that writes, from a parameter that `is_optional`.
    fn argument(&self, is_optional: bool) -> String {
        let name = &self.type_name;
        let is_enum = matches!(
            self.parameter_type,
            ParameterType::IntEnum | ParameterType::TextEnum
        );
        match (self.is_multiple, is_optional) {
            (true, _) if is_enum => format!("values, {name}::value"),
            (true, _) => "values, |value| value".to_owned(),
            (false, true) if is_enum => format!("value.into_option().map({name}::value)"),
            (false, true) => "value".to_owned(),
            (false, false) => match self.parameter_type {
                ParameterType::Plain | ParameterType::Reference => "value".to_owned(),
                ParameterType::Into => "value.into()".to_owned(),
                ParameterType::IntEnum | ParameterType::TextEnum => "value.value()".to_owned(),
            },
        }
    }
}

/// The setter of `member` on `builder`.
///
/// That of a required member leads to the stage `next`. That of an optional member has none,
/// and gives the builder back as it is.
///
/// `start` is set where a group instance starts with a component: it is the member that the
/// instance starts with, which the builder of the component takes first.
fn emit_setter(
    member: SettableMember<'_>,
    builder: &Builder,
    next: Option<&str>,
    start: Option<&str>,
    names: &Names,
    imports: &mut Imports,
) -> String {
    let (returns, returned) = match next {
        Some(stage) => (
            builder.at(stage, BORROWED),
            format!("{}(self.0, PhantomData)", builder.name),
        ),
        None => ("Self".to_owned(), "self".to_owned()),
    };
    let receiver = builder.receiver();
    match member.0 {
        dictionary::Member::Field { field, .. } => {
            let name = names.accessor(field);
            let value = Value::of(field, names, imports);
            let (lifetime, taken) = match next {
                Some(_) => (String::new(), value.required_type()),
                None => {
                    imports.runtime.insert("IntoOption");
                    let lifetime = if value.borrows() {
                        format!("<{BORROWED}>")
                    } else {
                        String::new()
                    };
                    let taken = format!("impl IntoOption<{}>", value.typed(Some(BORROWED)));
                    (lifetime, taken)
                }
            };
            let parameter = value.parameter();
            let argument = value.argument(next.is_none());
            let starts = match start {
                Some(_) => ", which starts a group instance",
                None => "",
            };
            let summary = format!("The {} ({}) field{starts}.", code(&field.name), field.tag);
            format!(
                "{}    pub fn {name}{lifetime}({receiver}, {parameter}: {taken}) -> {returns} {{\n        self.0.{}({}, {argument});\n        {returned}\n    }}\n",
                member_docs(&summary, &field.name, name),
                value.method,
                value.tags,
            )
        }
        dictionary::Member::Component(component) => {
            let name = names.component_accessor(component);
            let part = Builder::of_part(component.name());
            let required = split_into_required_and_optional(component.members()).0;
            // The member that the builder of the component takes first.
            let first = start.or_else(|| required.first().map(|first| first.name()));
            imports.builders.insert(part.name.clone());
            imports.required.extend(first.map(str::to_owned));
            format!(
                "    /// The {} component, whose members `fields` sets.\n    pub fn {name}(\n        {receiver},\n        fields: impl FnOnce({}) -> {},\n    ) -> {returns} {{\n        fields({}({}, PhantomData));\n        {returned}\n    }}\n",
                code(component.name()),
                part.at(&first.map_or_else(|| READY.to_owned(), stage_name), "'_"),
                part.at(READY, "'_"),
                part.name,
                builder.lent(),
            )
        }
        dictionary::Member::Group(group) => {
            let name = names.group_accessor(group);
            let instances = instances_builder_type_name(names.group_type(group));
            // The builders of a group that a component declares are in a file of their own.
            if matches!(group.declared_in(), MemberContext::Component(_)) {
                imports.builders.insert(instances.clone());
            }
            let count_field = group.count_field();
            let summary = format!(
                "The {} ({}) group, whose instances `instances` adds.",
                code(&count_field.name),
                count_field.tag
            );
            // A group at a stage is required, and is refused with no instances.
            let finish = match next {
                Some(_) => "finish_required",
                None => "finish",
            };
            format!(
                "{}    pub fn {name}(\n        {receiver},\n        instances: impl FnOnce({instances}<'_>) -> {instances}<'_>,\n    ) -> {returns} {{\n        instances({instances}::begin({})).0.{finish}();\n        {returned}\n    }}\n",
                member_docs(&summary, &count_field.name, name),
                builder.lent(),
            )
        }
    }
}

/// A type of `refix_message` that a setter takes, imported.
fn runtime_type(name: &'static str, imports: &mut Imports) -> &'static str {
    imports.runtime.insert(name);
    name
}

/// The enum of a field, imported.
fn enum_type<'a>(field: &Field, names: &'a Names, imports: &mut Imports) -> &'a str {
    let name = names.enum_type(field);
    imports.root.insert(name.to_owned());
    name
}

#[cfg(test)]
mod tests {
    use refix_dictionary::{MemberContext, quickfix};

    use super::{builder_files, builder_types};
    use crate::Owner;
    use crate::rust::modules::File;
    use crate::rust::names::Names;
    use crate::test_utils::instrument_dictionary;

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
      <field name="TradeCondition" required="Y"/>
      <field name="OrdType" required="N"/>
      <field name="PartyRole" required="N"/>
      <field name="ExecInst" required="N"/>
      <field name="DeskOrderHandlingInst" required="N"/>
    </message>
    <message name="News" msgtype="B" msgcat="app">
      <group name="NoLinesOfText" required="Y">
        <field name="Text" required="N"/>
        <group name="NoRoutingIDs" required="N">
          <field name="RoutingID" required="N"/>
        </group>
      </group>
    </message>
    <message name="MarketDataRequest" msgtype="V" msgcat="app">
      <group name="NoRelatedSym" required="N">
        <component name="Instrument" required="N"/>
      </group>
    </message>
    <message name="SecurityDefinition" msgtype="d" msgcat="app">
      <group name="NoLegs" required="N">
        <component name="InstrumentLeg" required="N"/>
      </group>
    </message>
  </messages>
  <trailer/>
  <components>
    <component name="Instrument">
      <field name="Symbol" required="N"/>
      <field name="SecurityID" required="Y"/>
    </component>
    <component name="InstrumentLeg">
      <component name="Instrument" required="N"/>
      <field name="LegSide" required="N"/>
    </component>
  </components>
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
    <field number="277" name="TradeCondition" type="MULTIPLEVALUESTRING">
      <value enum="A" description="CASH"/>
    </field>
    <field number="18" name="ExecInst" type="MULTIPLEVALUESTRING">
      <value enum="1" description="NOT_HELD"/>
    </field>
    <field number="1035" name="DeskOrderHandlingInst" type="MULTIPLESTRINGVALUE"/>
    <field number="33" name="NoLinesOfText" type="NUMINGROUP"/>
    <field number="58" name="Text" type="STRING"/>
    <field number="215" name="NoRoutingIDs" type="NUMINGROUP"/>
    <field number="217" name="RoutingID" type="STRING"/>
    <field number="146" name="NoRelatedSym" type="NUMINGROUP"/>
    <field number="555" name="NoLegs" type="NUMINGROUP"/>
    <field number="55" name="Symbol" type="STRING"/>
    <field number="48" name="SecurityID" type="STRING"/>
    <field number="624" name="LegSide" type="CHAR"/>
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
            "    pub fn order_qty(mut self, value: impl Into<Decimal>) -> NewOrderSingleBuilder {\n"
        ));
        assert!(code.contains(
            "    /// Returns the message, or the first field or group that could not be written.\n    pub fn build(self) -> Result<NewOrderSingle, WriteError> {\n"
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
    fn a_multiple_value_field_is_set_from_a_slice_of_its_values() {
        let code = code_of("OrderCancelRequest");

        assert!(code.contains(
            "    pub fn trade_condition(mut self, values: &[TradeCondition<'_>]) -> OrderCancelRequestBuilder {\n        self.0.write_multiple_values(Tag(277), values, TradeCondition::value);\n"
        ));
        assert!(code.contains(
            "    pub fn exec_inst<'a>(mut self, values: impl IntoOption<&'a [ExecInst<'a>]>) -> Self {\n        self.0.write_multiple_values(Tag(18), values, ExecInst::value);\n"
        ));
        assert!(code.contains(
            "    pub fn desk_order_handling_inst<'a>(mut self, values: impl IntoOption<&'a [&'a str]>) -> Self {\n        self.0.write_multiple_values(Tag(1035), values, |value| value);\n"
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
    fn a_field_that_framing_or_a_session_writes_has_no_setter() {
        let xml = r#"<fix type="FIX" major="4" minor="4" servicepack="0">
  <header/>
  <messages>
    <message name="News" msgtype="B" msgcat="app">
      <field name="MsgType" required="Y"/>
      <field name="PossDupFlag" required="Y"/>
      <field name="Text" required="Y"/>
    </message>
  </messages>
  <trailer/>
  <components/>
  <fields>
    <field number="35" name="MsgType" type="STRING"/>
    <field number="43" name="PossDupFlag" type="BOOLEAN"/>
    <field number="58" name="Text" type="STRING"/>
  </fields>
</fix>"#;
        let dictionary = quickfix::parse(xml).unwrap().dictionary;
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();

        let files = builder_files(&dictionary, &names);

        let code = &files[0].code;
        assert!(code.contains("    pub fn builder() -> NewsBuilder<NeedsText> {\n"));
        assert!(!code.contains("fn msg_type("));
        assert!(!code.contains("fn poss_dup_flag("));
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
            [
                "Ready",
                "NeedsClOrdID",
                "NeedsInstrument",
                "NeedsInstrumentLeg",
                "NeedsLinesOfText",
                "NeedsOrderQty",
                "NeedsRawData",
                "NeedsRoutingID",
                "NeedsSecurityID",
                "NeedsSymbol",
                "NeedsText",
                "NeedsTradeCondition"
            ]
        );
        assert!(stages.code.starts_with(
            "/// The stage of a builder that has every required member.\npub struct Ready;\n\n/// The stage of a builder that takes `ClOrdID` next.\npub struct NeedsClOrdID;\n"
        ));
    }

    fn code_with_components(name: &str) -> String {
        let dictionary = instrument_dictionary();
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();
        let files = builder_files(&dictionary, &names);
        let file = files.iter().find(|file| file.name == name);
        file.unwrap().code.clone()
    }

    #[test]
    fn a_required_component_is_a_stage_whose_setter_takes_a_closure() {
        let code = code_with_components("NewOrderSingle");

        assert!(code.contains(
            "impl NewOrderSingleBuilder<NeedsInstrument> {\n    /// The `Instrument` component, whose members `fields` sets.\n    pub fn instrument(\n        mut self,\n        fields: impl FnOnce(InstrumentBuilder<'_, NeedsSymbol>) -> InstrumentBuilder<'_>,\n    ) -> NewOrderSingleBuilder {\n        fields(InstrumentBuilder(&mut self.0, PhantomData));\n        NewOrderSingleBuilder(self.0, PhantomData)\n    }\n}\n"
        ));
        assert!(code.contains(
            "use super::{InstrumentBuilder, OrderQtyDataBuilder};\nuse super::stages::{NeedsClOrdID, NeedsInstrument, NeedsSymbol, Ready};\n"
        ));
    }

    #[test]
    fn an_optional_component_is_set_at_the_last_stage() {
        let code = code_with_components("NewOrderSingle");

        assert!(code.contains(
            "impl NewOrderSingleBuilder {\n    /// The `OrderQtyData` component, whose members `fields` sets.\n    pub fn order_qty_data(\n        mut self,\n        fields: impl FnOnce(OrderQtyDataBuilder<'_>) -> OrderQtyDataBuilder<'_>,\n    ) -> Self {\n        fields(OrderQtyDataBuilder(&mut self.0, PhantomData));\n        self\n    }\n"
        ));
    }

    #[test]
    fn the_builder_of_a_component_borrows_that_of_the_message() {
        let code = code_with_components("Instrument");

        assert!(code.contains(
            "pub struct InstrumentBuilder<'a, Stage = Ready>(\n    pub(super) &'a mut MessageBuilder,\n    pub(super) PhantomData<Stage>,\n);\n"
        ));
        assert!(code.contains(
            "impl<'a> InstrumentBuilder<'a, NeedsSymbol> {\n    /// The `Symbol` (55) field.\n    #[doc(alias = \"Symbol\")]\n    pub fn symbol(self, value: &str) -> InstrumentBuilder<'a> {\n        self.0.write_str(Tag(55), value);\n        InstrumentBuilder(self.0, PhantomData)\n    }\n}\n"
        ));
    }

    #[test]
    fn a_component_lends_the_builder_of_the_message_to_a_component_it_holds() {
        let code = code_with_components("Instrument");

        assert!(code.contains(
            "    /// The `SecurityXML` component, whose members `fields` sets.\n    pub fn security_xml(\n        self,\n        fields: impl FnOnce(SecurityXMLBuilder<'_>) -> SecurityXMLBuilder<'_>,\n    ) -> Self {\n        fields(SecurityXMLBuilder(&mut *self.0, PhantomData));\n        self\n    }\n}\n"
        ));
    }

    #[test]
    fn a_component_with_nothing_to_set_at_a_stage_has_no_impl_for_it() {
        let code = code_with_components("OrderQtyData");

        assert_eq!(code.matches("impl ").count(), 2);
        assert!(code.contains("impl OrderQtyDataBuilder<'_> {\n"));
    }

    #[test]
    fn a_component_is_copied_at_any_stage() {
        let code = code_with_components("Instrument");

        assert!(code.contains(
            "impl<'a, Stage> InstrumentBuilder<'a, Stage> {\n    /// Copies the fields of `source`.\n    pub fn copy_from(self, source: Instrument<'_>) -> InstrumentBuilder<'a> {\n        self.0.copy_known(source.raw(), &Instrument::known_tags().get(), &[SecAltIDGrp::TABLE]);\n        InstrumentBuilder(self.0, PhantomData)\n    }\n}\n"
        ));
    }

    #[test]
    fn a_group_has_a_builder_that_adds_its_instances() {
        let code = code_with_components("SecAltIDGrp");

        assert!(code.contains(
            "/// Adds the instances of the `NoSecurityAltID` (454) group to the message being built.\npub struct SecAltIDGrpInstancesBuilder<'a>(pub(super) GroupBuilder<'a>);\n"
        ));
        assert!(code.contains(
            "    pub fn instance(\n        mut self,\n        fields: impl FnOnce(SecAltIDGrpBuilder<'_, NeedsSecurityAltID>) -> SecAltIDGrpBuilder<'_>,\n    ) -> Self {\n        fields(SecAltIDGrpBuilder(self.0.begin_instance(), PhantomData));\n        self\n    }\n"
        ));
        assert!(code.contains(
            "    pub fn instances<T>(\n        mut self,\n        items: impl IntoIterator<Item = T>,\n        mut fields: impl FnMut(SecAltIDGrpBuilder<'_, NeedsSecurityAltID>, T) -> SecAltIDGrpBuilder<'_>,\n    ) -> Self {\n        for item in items {\n            fields(SecAltIDGrpBuilder(self.0.begin_instance(), PhantomData), item);\n        }\n        self\n    }\n"
        ));
    }

    #[test]
    fn an_instance_starts_at_the_stage_of_its_first_field_whatever_its_flag() {
        let code = code_with_components("SecAltIDGrp");

        assert!(code.contains(
            "pub struct SecAltIDGrpBuilder<'a, Stage = Ready>(\n    pub(super) &'a mut MessageBuilder,\n    pub(super) PhantomData<Stage>,\n);\n"
        ));
        assert!(code.contains(
            "impl<'a> SecAltIDGrpBuilder<'a, NeedsSecurityAltID> {\n    /// The `SecurityAltID` (455) field.\n    #[doc(alias = \"SecurityAltID\")]\n    pub fn security_alt_id(self, value: &str) -> SecAltIDGrpBuilder<'a> {\n"
        ));
    }

    #[test]
    fn the_builders_of_a_group_that_a_message_declares_follow_its_builder() {
        let files = files();
        let news = files.iter().find(|file| file.name == "News").unwrap();

        assert_eq!(
            news.uses.defined,
            [
                "NewsBuilder",
                "NewsLinesOfTextInstancesBuilder",
                "NewsLinesOfTextBuilder",
                "NewsLinesOfTextRoutingIDsInstancesBuilder",
                "NewsLinesOfTextRoutingIDsBuilder",
            ]
        );
        let builder = news.code.find("pub struct NewsBuilder<").unwrap();
        let lines = news
            .code
            .find("pub struct NewsLinesOfTextBuilder<")
            .unwrap();
        let routing_ids = news
            .code
            .find("pub struct NewsLinesOfTextRoutingIDsBuilder<");
        assert!(builder < lines && lines < routing_ids.unwrap());
    }

    #[test]
    fn an_optional_group_is_set_at_the_last_stage_through_the_builder_of_its_instances() {
        let code = code_with_components("Instrument");

        assert!(code.contains(
            "impl InstrumentBuilder<'_> {\n    /// The `NoSecurityAltID` (454) group, whose instances `instances` adds.\n    #[doc(alias = \"NoSecurityAltID\")]\n    pub fn security_alt_id(\n        self,\n        instances: impl FnOnce(SecAltIDGrpInstancesBuilder<'_>) -> SecAltIDGrpInstancesBuilder<'_>,\n    ) -> Self {\n        instances(SecAltIDGrpInstancesBuilder::begin(&mut *self.0)).0.finish();\n        self\n    }\n"
        ));
        assert!(code.contains("use super::{SecAltIDGrpInstancesBuilder, SecurityXMLBuilder};\n"));
    }

    #[test]
    fn a_required_group_is_a_stage() {
        let code = code_of("News");

        assert!(code.contains(
            "impl NewsBuilder<NeedsLinesOfText> {\n    /// The `NoLinesOfText` (33) group, whose instances `instances` adds.\n    #[doc(alias = \"NoLinesOfText\")]\n    pub fn lines_of_text(\n        mut self,\n        instances: impl FnOnce(NewsLinesOfTextInstancesBuilder<'_>) -> NewsLinesOfTextInstancesBuilder<'_>,\n    ) -> NewsBuilder {\n        instances(NewsLinesOfTextInstancesBuilder::begin(&mut self.0)).0.finish_required();\n        NewsBuilder(self.0, PhantomData)\n    }\n}\n"
        ));
    }

    #[test]
    fn a_builder_does_not_import_the_builders_its_own_file_defines() {
        let code = code_of("News");

        assert!(code.contains(
            "use super::super::{News, NewsLinesOfText, NewsLinesOfTextRoutingIDs};\nuse super::stages::{NeedsLinesOfText, NeedsRoutingID, NeedsText, Ready};\n\n"
        ));
        assert!(code.contains("    pub fn routing_ids(\n        self,\n"));
    }

    #[test]
    fn a_group_begins_with_the_tags_of_an_instance_in_the_order_of_the_dictionary() {
        assert!(code_of("News").contains(
            "impl<'a> NewsLinesOfTextInstancesBuilder<'a> {\n    /// The tags of an instance, in the order of the dictionary.\n    const ORDER: &'static [Tag] = &[Tag(58), Tag(215)];\n\n    /// Starts the group in the message being built.\n    pub(super) fn begin(builder: &'a mut MessageBuilder) -> Self {\n        Self(builder.begin_group(Tag(33), Self::ORDER))\n    }\n"
        ));
        assert!(
            code_of("MarketDataRequest")
                .contains("    const ORDER: &'static [Tag] = &[Tag(55), Tag(48)];\n")
        );
    }

    #[test]
    fn an_instance_that_starts_with_a_component_hands_its_builder_over_at_the_first_field() {
        let code = code_of("MarketDataRequest");

        assert!(code.contains(
            "impl<'a> MarketDataRequestRelatedSymBuilder<'a, NeedsInstrument> {\n    /// The `Instrument` component, whose members `fields` sets.\n    pub fn instrument(\n        self,\n        fields: impl FnOnce(InstrumentBuilder<'_, NeedsSymbol>) -> InstrumentBuilder<'_>,\n    ) -> MarketDataRequestRelatedSymBuilder<'a> {\n"
        ));
    }

    #[test]
    fn a_component_that_starts_an_instance_takes_its_first_field_before_its_required_members() {
        let code = code_of("Instrument");

        assert!(code.contains(
            "impl<'a> InstrumentBuilder<'a, NeedsSymbol> {\n    /// The `Symbol` (55) field, which starts a group instance.\n    #[doc(alias = \"Symbol\")]\n    pub fn symbol(self, value: &str) -> InstrumentBuilder<'a, NeedsSecurityID> {\n        self.0.write_str(Tag(55), value);\n        InstrumentBuilder(self.0, PhantomData)\n    }\n}\n\nimpl<'a> InstrumentBuilder<'a, NeedsSecurityID> {\n"
        ));
    }

    #[test]
    fn a_component_that_starts_an_instance_with_a_component_hands_its_builder_over_likewise() {
        let code = code_of("InstrumentLeg");

        assert!(code.contains(
            "impl<'a> InstrumentLegBuilder<'a, NeedsSymbol> {\n    /// The `Instrument` component, whose members `fields` sets.\n    pub fn instrument(\n        self,\n        fields: impl FnOnce(InstrumentBuilder<'_, NeedsSymbol>) -> InstrumentBuilder<'_>,\n    ) -> InstrumentLegBuilder<'a> {\n"
        ));
    }

    /// The files of a dictionary whose header lists `members` after a framing and a session field.
    fn files_with_header(members: &str) -> Vec<File> {
        let xml = format!(
            r#"<fix type="FIX" major="4" minor="4" servicepack="0">
  <header>
    <field name="BeginString" required="Y"/>
    <field name="SenderCompID" required="Y"/>
    {members}
  </header>
  <messages>
    <message name="Heartbeat" msgtype="0" msgcat="admin">
      <field name="TestReqID" required="N"/>
    </message>
    <message name="TestRequest" msgtype="1" msgcat="admin">
      <field name="TestReqID" required="Y"/>
    </message>
  </messages>
  <trailer/>
  <components/>
  <fields>
    <field number="8" name="BeginString" type="STRING"/>
    <field number="49" name="SenderCompID" type="STRING"/>
    <field number="50" name="SenderSubID" type="STRING"/>
    <field number="627" name="NoHops" type="NUMINGROUP"/>
    <field number="628" name="HopCompID" type="STRING"/>
    <field number="112" name="TestReqID" type="STRING"/>
  </fields>
</fix>"#
        );
        let dictionary = quickfix::parse(&xml).unwrap().dictionary;
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();
        builder_files(&dictionary, &names)
    }

    const SENDER_SUB_ID: &str = r#"<field name="SenderSubID" required="Y"/>"#;

    const HOPS: &str =
        r#"<group name="NoHops" required="N"><field name="HopCompID" required="N"/></group>"#;

    #[test]
    fn the_header_has_a_builder_for_what_an_application_gives() {
        let files = files_with_header(SENDER_SUB_ID);
        let header = files.iter().find(|file| file.name == "Header").unwrap();

        assert!(header.code.contains(
            "/// It has no setter for a field that framing or a session writes.\npub struct HeaderBuilder<'a>(pub(super) &'a mut MessageBuilder);\n"
        ));
        assert!(header.code.contains("    pub fn sender_sub_id<'a>("));
        assert!(!header.code.contains("fn begin_string("));
        assert!(!header.code.contains("fn sender_comp_id("));
    }

    #[test]
    fn a_required_member_of_the_header_is_not_a_stage() {
        let files = files_with_header(SENDER_SUB_ID);
        let header = files.iter().find(|file| file.name == "Header").unwrap();

        assert!(header.code.starts_with(
            "use refix_message::{IntoOption, MessageBuilder, Tag};\n\nuse super::super::Header;\n\n/// Writes the header fields"
        ));
        assert!(header.code.contains(
            "impl HeaderBuilder<'_> {\n    /// The `SenderSubID` (50) field.\n    #[doc(alias = \"SenderSubID\")]\n    pub fn sender_sub_id<'a>(self, value: impl IntoOption<&'a str>) -> Self {\n        self.0.write_str(Tag(50), value);\n        self\n    }\n\n    /// Copies the fields of `source` that an application gives.\n    pub fn copy_from(self, source: Header<'_>) -> Self {\n        self.0.copy_known(source.raw(), &Header::known_tags().get(), &[]);\n        self\n    }\n}\n"
        ));
    }

    #[test]
    fn the_builders_of_a_group_that_the_header_declares_follow_its_builder() {
        let files = files_with_header(HOPS);
        let header = files.iter().find(|file| file.name == "Header").unwrap();

        assert_eq!(
            header.uses.defined,
            [
                "HeaderBuilder",
                "HeaderHopsInstancesBuilder",
                "HeaderHopsBuilder"
            ]
        );
        assert!(header.code.starts_with(
            "use std::marker::PhantomData;\n\nuse refix_message::{GroupBuilder, MessageBuilder, Tag};\n\nuse super::super::{Header, HeaderHops};\nuse super::stages::{NeedsHopCompID, Ready};\n\n"
        ));
        assert!(header.code.contains("    pub fn hops(\n        self,\n"));
    }

    #[test]
    fn a_header_with_nothing_for_an_application_to_give_has_no_builder() {
        let files = files_with_header("");
        let request = files.iter().find(|file| file.name == "TestRequest");

        assert!(files.iter().all(|file| file.name != "Header"));
        assert!(!request.unwrap().code.contains("fn header("));
    }

    #[test]
    fn a_message_takes_its_header_at_the_stage_it_starts_at() {
        let files = files_with_header(SENDER_SUB_ID);
        let request = files.iter().find(|file| file.name == "TestRequest");
        let code = &request.unwrap().code;

        assert!(code.contains(
            "impl TestRequestBuilder<NeedsTestReqID> {\n    /// The header fields that an application gives, which `fields` sets.\n    ///\n    /// A message holds them before its other fields, so they are set before any other member.\n    pub fn header(\n        mut self,\n        fields: impl FnOnce(HeaderBuilder<'_>) -> HeaderBuilder<'_>,\n    ) -> Self {\n        fields(HeaderBuilder(&mut self.0));\n        self\n    }\n}\n\nimpl TestRequestBuilder<NeedsTestReqID> {\n"
        ));
        assert!(code.contains("use super::HeaderBuilder;\n"));
    }

    #[test]
    fn a_message_with_no_required_member_takes_its_header_at_the_last_stage() {
        let files = files_with_header(SENDER_SUB_ID);
        let heartbeat = files.iter().find(|file| file.name == "Heartbeat");

        assert!(heartbeat.unwrap().code.contains(
            "impl HeartbeatBuilder {\n    /// The header fields that an application gives, which `fields` sets.\n"
        ));
    }

    #[test]
    fn the_types_of_the_builders_are_each_named_once() {
        let dictionary = instrument_dictionary();
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();

        let types = builder_types(&dictionary, &names);

        let component = |name: &str| Owner::Component(name.to_owned());
        let group = Owner::Group(
            MemberContext::Component("SecAltIDGrp".to_owned()).group("NoSecurityAltID"),
        );
        assert_eq!(
            types,
            [
                ("SecAltIDGrpInstancesBuilder".to_owned(), group.clone()),
                ("SecAltIDGrpBuilder".to_owned(), group),
                (
                    "NeedsSecurityAltID".to_owned(),
                    Owner::Field("SecurityAltID".to_owned())
                ),
                ("InstrumentBuilder".to_owned(), component("Instrument")),
                ("NeedsSymbol".to_owned(), Owner::Field("Symbol".to_owned())),
                ("SecurityXMLBuilder".to_owned(), component("SecurityXML")),
                ("OrderQtyDataBuilder".to_owned(), component("OrderQtyData")),
                (
                    "NewOrderSingleBuilder".to_owned(),
                    Owner::Message("NewOrderSingle".to_owned())
                ),
                (
                    "NeedsClOrdID".to_owned(),
                    Owner::Field("ClOrdID".to_owned())
                ),
                ("NeedsInstrument".to_owned(), component("Instrument")),
            ]
        );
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
