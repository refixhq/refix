# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.9.1](https://github.com/refixhq/refix/compare/refix-message-v0.9.0...refix-message-v0.9.1) - 2027-01-02

### Added

- *(session)* send heartbeats ([#290](https://github.com/refixhq/refix/pull/290))

## [0.9.0](https://github.com/refixhq/refix/compare/refix-message-v0.8.1...refix-message-v0.9.0) - 2026-12-28

### Added

- *(message)* [**breaking**] refuse a field that is set twice ([#288](https://github.com/refixhq/refix/pull/288))

## [0.8.1](https://github.com/refixhq/refix/compare/refix-message-v0.8.0...refix-message-v0.8.1) - 2026-12-27

### Other

- say what works today instead of warning about it ([#284](https://github.com/refixhq/refix/pull/284))

## [0.8.0](https://github.com/refixhq/refix/compare/refix-message-v0.7.0...refix-message-v0.8.0) - 2026-12-22

### Added

- *(codegen)* [**breaking**] take an integer where a decimal is given ([#280](https://github.com/refixhq/refix/pull/280))
- *(message)* [**breaking**] return an error for a date or time that does not exist ([#279](https://github.com/refixhq/refix/pull/279))
- *(codegen)* copy a component into a message being built ([#278](https://github.com/refixhq/refix/pull/278))

## [0.7.0](https://github.com/refixhq/refix/compare/refix-message-v0.6.0...refix-message-v0.7.0) - 2026-12-22

### Added

- *(codegen)* [**breaking**] build groups ([#270](https://github.com/refixhq/refix/pull/270))
- *(codegen)* [**breaking**] build a message with a staged builder ([#268](https://github.com/refixhq/refix/pull/268))
- *(message)* [**breaking**] give the session's fields a type ([#267](https://github.com/refixhq/refix/pull/267))
- *(message)* [**breaking**] frame a typed message ([#266](https://github.com/refixhq/refix/pull/266))
- *(session)* [**breaking**] send a typed message ([#265](https://github.com/refixhq/refix/pull/265))
- *(message)* name the framing and session fields ([#264](https://github.com/refixhq/refix/pull/264))

## [0.6.0](https://github.com/refixhq/refix/compare/refix-message-v0.5.0...refix-message-v0.6.0) - 2026-12-10

### Added

- [**breaking**] refuse a session field in the body of a frame ([#244](https://github.com/refixhq/refix/pull/244))
- [**breaking**] copy the fields of a scope ([#243](https://github.com/refixhq/refix/pull/243))
- copy a message field by field ([#242](https://github.com/refixhq/refix/pull/242))
- [**breaking**] require an optional field where it is read ([#240](https://github.com/refixhq/refix/pull/240))

## [0.5.0](https://github.com/refixhq/refix/compare/refix-message-v0.4.9...refix-message-v0.5.0) - 2026-12-08

### Added

- read and write unsigned integers in Python ([#236](https://github.com/refixhq/refix/pull/236))
- [**breaking**] read counts, lengths and sequence numbers as unsigned ([#234](https://github.com/refixhq/refix/pull/234))
- [**breaking**] say whether a field is missing or invalid ([#231](https://github.com/refixhq/refix/pull/231))

## [0.4.9](https://github.com/refixhq/refix/compare/refix-message-v0.4.8...refix-message-v0.4.9) - 2026-12-01

### Other

- reserve room on a writer's first write ([#216](https://github.com/refixhq/refix/pull/216))

## [0.4.8](https://github.com/refixhq/refix/compare/refix-message-v0.4.7...refix-message-v0.4.8) - 2026-11-28

### Added

- frame a header and a body into a message ([#211](https://github.com/refixhq/refix/pull/211))
- write typed values into a raw message ([#210](https://github.com/refixhq/refix/pull/210))
- write fields into a raw message ([#208](https://github.com/refixhq/refix/pull/208))

### Other

- describe writing raw messages ([#214](https://github.com/refixhq/refix/pull/214))

## [0.4.7](https://github.com/refixhq/refix/compare/refix-message-v0.4.6...refix-message-v0.4.7) - 2026-11-25

### Added

- add known tags merged on first use ([#200](https://github.com/refixhq/refix/pull/200))

## [0.4.6](https://github.com/refixhq/refix/compare/refix-message-v0.4.5...refix-message-v0.4.6) - 2026-11-20

### Added

- display the known fields of a scope ([#178](https://github.com/refixhq/refix/pull/178))
- *(python)* add group declarations ([#176](https://github.com/refixhq/refix/pull/176))

## [0.4.5](https://github.com/refixhq/refix/compare/refix-message-v0.4.4...refix-message-v0.4.5) - 2026-11-16

### Other

- say FIX protocol in the package descriptions ([#158](https://github.com/refixhq/refix/pull/158))

## [0.4.4](https://github.com/refixhq/refix/compare/refix-message-v0.4.3...refix-message-v0.4.4) - 2026-11-16

### Added

- make TokenizeError a standard error and print generated messages ([#151](https://github.com/refixhq/refix/pull/151))

### Other

- add the guides, benchmarks, reference and roadmap ([#149](https://github.com/refixhq/refix/pull/149))

## [0.4.3](https://github.com/refixhq/refix/compare/refix-message-v0.4.2...refix-message-v0.4.3) - 2026-11-16

### Added

- print messages in wire form ([#139](https://github.com/refixhq/refix/pull/139))

### Other

- point the packages at refix.dev ([#148](https://github.com/refixhq/refix/pull/148))
- declare the minimum Rust version ([#145](https://github.com/refixhq/refix/pull/145))

## [0.4.2](https://github.com/refixhq/refix/compare/refix-message-v0.4.1...refix-message-v0.4.2) - 2026-11-14

### Other

- look up length tags in a bitmap ([#135](https://github.com/refixhq/refix/pull/135))
- check for an empty tag with a flag ([#134](https://github.com/refixhq/refix/pull/134))
- parse the tag in the same pass that finds its end ([#132](https://github.com/refixhq/refix/pull/132))
- add Criterion benchmarks for the tokenizer ([#131](https://github.com/refixhq/refix/pull/131))

## [0.4.1](https://github.com/refixhq/refix/compare/refix-message-v0.4.0...refix-message-v0.4.1) - 2026-11-13

### Added

- read messages logged with ^A for SOH ([#127](https://github.com/refixhq/refix/pull/127))
- add a lenient log reader ([#125](https://github.com/refixhq/refix/pull/125))

## [0.4.0](https://github.com/refixhq/refix/compare/refix-message-v0.3.4...refix-message-v0.4.0) - 2026-11-02

### Added

- [**breaking**] take a dialect in place of extra length tags ([#120](https://github.com/refixhq/refix/pull/120))

## [0.3.4](https://github.com/refixhq/refix/compare/refix-message-v0.3.3...refix-message-v0.3.4) - 2026-11-01

### Added

- convert decimals to and from bigdecimal ([#114](https://github.com/refixhq/refix/pull/114))
- convert decimals to and from rust_decimal ([#113](https://github.com/refixhq/refix/pull/113))
- convert dates, times and timestamps to and from time ([#112](https://github.com/refixhq/refix/pull/112))
- convert dates, times and timestamps to and from chrono ([#111](https://github.com/refixhq/refix/pull/111))
- convert dates, times and timestamps to and from jiff ([#110](https://github.com/refixhq/refix/pull/110))
- split timestamps into dates and times ([#102](https://github.com/refixhq/refix/pull/102))
- read FIX MonthYear fields ([#100](https://github.com/refixhq/refix/pull/100))
- read FIX booleans ([#99](https://github.com/refixhq/refix/pull/99))
- read FIX times ([#98](https://github.com/refixhq/refix/pull/98))
- read FIX dates ([#97](https://github.com/refixhq/refix/pull/97))
- read FIX timestamps ([#96](https://github.com/refixhq/refix/pull/96))

### Fixed

- declare the minimum versions of the conversion crates ([#115](https://github.com/refixhq/refix/pull/115))

## [0.3.3](https://github.com/refixhq/refix/compare/refix-message-v0.3.2...refix-message-v0.3.3) - 2026-10-17

### Added

- read FIX floats as decimals ([#91](https://github.com/refixhq/refix/pull/91))

## [0.3.2](https://github.com/refixhq/refix/compare/refix-message-v0.3.1...refix-message-v0.3.2) - 2026-10-10

### Other

- give each package its own README ([#87](https://github.com/refixhq/refix/pull/87))

## [0.3.1](https://github.com/refixhq/refix/compare/refix-message-v0.3.0...refix-message-v0.3.1) - 2026-10-10

### Fixed

- allow publishing the generated stock crate ([#79](https://github.com/refixhq/refix/pull/79))

### Other

- move the fuzz crate to the repo root ([#82](https://github.com/refixhq/refix/pull/82))

## [0.3.0](https://github.com/refixhq/refix/compare/refix-message-v0.2.0...refix-message-v0.3.0) - 2026-10-08

### Added

- walk groups with tables built at runtime ([#66](https://github.com/refixhq/refix/pull/66))
- type generated enums by their field's FIX type ([#62](https://github.com/refixhq/refix/pull/62))
- read typed group instances ([#59](https://github.com/refixhq/refix/pull/59))
- walk repeating groups over raw messages ([#57](https://github.com/refixhq/refix/pull/57))
- first cut of code emitter ([#43](https://github.com/refixhq/refix/pull/43))

### Other

- introduce a Tag newtype for FIX tag numbers ([#52](https://github.com/refixhq/refix/pull/52))
