# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.20.1](https://github.com/refixhq/refix/compare/python-v0.20.0...python-v0.20.1) - 2027-01-02

### Other

- updated the following local packages: refix-message

## [0.20.0](https://github.com/refixhq/refix/compare/python-v0.19.1...python-v0.20.0) - 2026-12-28

### Added

- *(message)* [**breaking**] refuse a field that is set twice ([#288](https://github.com/refixhq/refix/pull/288))

## [0.19.1](https://github.com/refixhq/refix/compare/python-v0.19.0...python-v0.19.1) - 2026-12-27

### Other

- say what works today instead of warning about it ([#284](https://github.com/refixhq/refix/pull/284))

## [0.19.0](https://github.com/refixhq/refix/compare/python-v0.18.0...python-v0.19.0) - 2026-12-22

### Added

- *(message)* [**breaking**] return an error for a date or time that does not exist ([#279](https://github.com/refixhq/refix/pull/279))

## [0.18.0](https://github.com/refixhq/refix/compare/python-v0.17.0...python-v0.18.0) - 2026-12-22

### Added

- *(codegen)* give a generated message its header keyword ([#273](https://github.com/refixhq/refix/pull/273))

## [0.17.0](https://github.com/refixhq/refix/compare/python-v0.16.0...python-v0.17.0) - 2026-12-22

### Added

- *(python)* [**breaking**] give a message its header fields ([#272](https://github.com/refixhq/refix/pull/272))
- *(codegen)* give a built message its header fields ([#271](https://github.com/refixhq/refix/pull/271))
- *(codegen)* [**breaking**] build groups ([#270](https://github.com/refixhq/refix/pull/270))
- *(codegen)* [**breaking**] build a message with a staged builder ([#268](https://github.com/refixhq/refix/pull/268))
- *(message)* [**breaking**] give the session's fields a type ([#267](https://github.com/refixhq/refix/pull/267))
- *(message)* [**breaking**] frame a typed message ([#266](https://github.com/refixhq/refix/pull/266))

## [0.16.0](https://github.com/refixhq/refix/compare/python-v0.15.0...python-v0.16.0) - 2026-12-11

### Added

- *(codegen)* generate typed constructors in Python ([#253](https://github.com/refixhq/refix/pull/253))
- *(codegen)* mark data lengths in Python ([#251](https://github.com/refixhq/refix/pull/251))

### Fixed

- *(python)* keep a data length that its class does not declare ([#257](https://github.com/refixhq/refix/pull/257))

### Other

- measure typed messages in the benchmarks ([#262](https://github.com/refixhq/refix/pull/262))
- *(python)* ship a wheel for each Python version ([#261](https://github.com/refixhq/refix/pull/261))
- *(python)* test each Python version and the stable ABI ([#260](https://github.com/refixhq/refix/pull/260))
- *(python)* make the raw object of a built part only when asked ([#259](https://github.com/refixhq/refix/pull/259))
- *(python)* copy a built component in one piece ([#258](https://github.com/refixhq/refix/pull/258))
- *(python)* write a decimal without formatting it ([#256](https://github.com/refixhq/refix/pull/256))
- *(python)* read the value of an enum member directly ([#255](https://github.com/refixhq/refix/pull/255))
- describe building typed messages ([#254](https://github.com/refixhq/refix/pull/254))

## [0.15.0](https://github.com/refixhq/refix/compare/python-v0.14.0...python-v0.15.0) - 2026-12-10

### Added

- *(python)* carry a precision with a timestamp ([#250](https://github.com/refixhq/refix/pull/250))
- *(python)* refuse a missing required keyword ([#249](https://github.com/refixhq/refix/pull/249))
- *(python)* write a data field with its length ([#248](https://github.com/refixhq/refix/pull/248))
- *(python)* pass components and groups as keywords ([#247](https://github.com/refixhq/refix/pull/247))
- *(python)* take enum members as keywords ([#246](https://github.com/refixhq/refix/pull/246))
- *(python)* build objects from keywords ([#245](https://github.com/refixhq/refix/pull/245))
- [**breaking**] refuse a session field in the body of a frame ([#244](https://github.com/refixhq/refix/pull/244))
- [**breaking**] copy the fields of a scope ([#243](https://github.com/refixhq/refix/pull/243))
- [**breaking**] generate required and unsigned reads for Python ([#237](https://github.com/refixhq/refix/pull/237))

## [0.14.0](https://github.com/refixhq/refix/compare/python-v0.13.1...python-v0.14.0) - 2026-12-08

### Added

- read and write unsigned integers in Python ([#236](https://github.com/refixhq/refix/pull/236))
- mark a Python field as required ([#235](https://github.com/refixhq/refix/pull/235))
- [**breaking**] say whether a field is missing or invalid ([#231](https://github.com/refixhq/refix/pull/231))

## [0.13.1](https://github.com/refixhq/refix/compare/python-v0.13.0...python-v0.13.1) - 2026-12-01

### Other

- measure writing in the benchmarks ([#218](https://github.com/refixhq/refix/pull/218))

## [0.13.0](https://github.com/refixhq/refix/compare/python-v0.12.0...python-v0.13.0) - 2026-11-28

### Added

- *(python)* write raw messages ([#213](https://github.com/refixhq/refix/pull/213))

### Other

- describe writing raw messages ([#214](https://github.com/refixhq/refix/pull/214))

## [0.12.0](https://github.com/refixhq/refix/compare/python-v0.11.0...python-v0.12.0) - 2026-11-25

### Added

- *(codegen)* [**breaking**] write a Python package with a module per message and component ([#203](https://github.com/refixhq/refix/pull/203))
- [**breaking**] keep a field that a scope and its component both list ([#194](https://github.com/refixhq/refix/pull/194))
- *(codegen)* [**breaking**] wrap received messages with from_raw in Python ([#193](https://github.com/refixhq/refix/pull/193))
- *(codegen)* [**breaking**] make a group's class its component in Python ([#192](https://github.com/refixhq/refix/pull/192))
- *(codegen)* [**breaking**] read component fields through their view in Python ([#191](https://github.com/refixhq/refix/pull/191))
- *(codegen)* generate a view for each component with fields in Python ([#190](https://github.com/refixhq/refix/pull/190))
- *(codegen)* [**breaking**] generate a view for each component with fields in Rust ([#187](https://github.com/refixhq/refix/pull/187))

### Other

- *(python)* write the test group classes as the generator does ([#198](https://github.com/refixhq/refix/pull/198))

## [0.11.0](https://github.com/refixhq/refix/compare/python-v0.10.0...python-v0.11.0) - 2026-11-21

### Added

- *(codegen)* [**breaking**] generate Python accessors as declarations ([#183](https://github.com/refixhq/refix/pull/183))

## [0.10.0](https://github.com/refixhq/refix/compare/python-v0.9.0...python-v0.10.0) - 2026-11-20

### Added

- *(codegen)* check the runtime version in generated Python ([#181](https://github.com/refixhq/refix/pull/181))
- *(python)* support copying messages ([#180](https://github.com/refixhq/refix/pull/180))
- *(python)* show only its own fields in the repr of a component ([#179](https://github.com/refixhq/refix/pull/179))
- *(python)* add view declarations ([#177](https://github.com/refixhq/refix/pull/177))
- *(python)* add group declarations ([#176](https://github.com/refixhq/refix/pull/176))
- *(python)* add field declarations for coded values ([#175](https://github.com/refixhq/refix/pull/175))
- *(python)* add field declarations for dates and times ([#174](https://github.com/refixhq/refix/pull/174))
- *(python)* add field declarations for text and numbers ([#173](https://github.com/refixhq/refix/pull/173))
- *(python)* add a base class for generated messages ([#171](https://github.com/refixhq/refix/pull/171))

## [0.9.0](https://github.com/refixhq/refix/compare/python-v0.8.3...python-v0.9.0) - 2026-11-17

### Added

- [**breaking**] generate groups declared in group instances ([#160](https://github.com/refixhq/refix/pull/160))

## [0.8.3](https://github.com/refixhq/refix/compare/python-v0.8.2...python-v0.8.3) - 2026-11-16

### Other

- say FIX protocol in the package descriptions ([#158](https://github.com/refixhq/refix/pull/158))

## [0.8.2](https://github.com/refixhq/refix/compare/python-v0.8.1...python-v0.8.2) - 2026-11-16

### Fixed

- accept any binary reader in read_log and give every tokenizer error a message ([#156](https://github.com/refixhq/refix/pull/156))

### Other

- update the guides and links for the latest release ([#154](https://github.com/refixhq/refix/pull/154))

## [0.8.1](https://github.com/refixhq/refix/compare/python-v0.8.0...python-v0.8.1) - 2026-11-16

### Other

- updated the following local packages: refix-message

## [0.8.0](https://github.com/refixhq/refix/compare/python-v0.7.1...python-v0.8.0) - 2026-11-16

### Added

- add repr to the Python messages ([#140](https://github.com/refixhq/refix/pull/140))
- [**breaking**] name group accessors after the count field ([#138](https://github.com/refixhq/refix/pull/138))

### Other

- point the packages at refix.dev ([#148](https://github.com/refixhq/refix/pull/148))
- declare the minimum Rust version ([#145](https://github.com/refixhq/refix/pull/145))
- link the benchmarks from the READMEs ([#144](https://github.com/refixhq/refix/pull/144))
- add docstrings to the Python classes ([#141](https://github.com/refixhq/refix/pull/141))

## [0.7.1](https://github.com/refixhq/refix/compare/python-v0.7.0...python-v0.7.1) - 2026-11-14

### Other

- add a Python comparison benchmark harness ([#129](https://github.com/refixhq/refix/pull/129))

## [0.7.0](https://github.com/refixhq/refix/compare/python-v0.6.0...python-v0.7.0) - 2026-11-13

### Added

- read messages logged with ^A for SOH ([#127](https://github.com/refixhq/refix/pull/127))
- [**breaking**] read logs as records with prefixes and diagnostics ([#126](https://github.com/refixhq/refix/pull/126))

## [0.6.0](https://github.com/refixhq/refix/compare/python-v0.5.0...python-v0.6.0) - 2026-11-02

### Added

- decode logs through a generated codec ([#122](https://github.com/refixhq/refix/pull/122))
- generate a dialect constant ([#121](https://github.com/refixhq/refix/pull/121))
- [**breaking**] take a dialect in place of extra length tags ([#120](https://github.com/refixhq/refix/pull/120))
- read each message as its type in generated code ([#118](https://github.com/refixhq/refix/pull/118))

## [0.5.0](https://github.com/refixhq/refix/compare/python-v0.4.0...python-v0.5.0) - 2026-11-01

### Added

- read DATA as bytes and warn on uninterpreted types in generated code ([#108](https://github.com/refixhq/refix/pull/108))
- read times and timestamps in generated code ([#107](https://github.com/refixhq/refix/pull/107))
- read BOOLEAN fields as bool in generated code ([#106](https://github.com/refixhq/refix/pull/106))
- read string subtypes, dates and MonthYear in generated code ([#105](https://github.com/refixhq/refix/pull/105))
- read float fields as decimals in generated code ([#104](https://github.com/refixhq/refix/pull/104))
- read times and timestamps from Python ([#103](https://github.com/refixhq/refix/pull/103))
- read booleans, dates and MonthYear from Python ([#101](https://github.com/refixhq/refix/pull/101))

## [0.4.0](https://github.com/refixhq/refix/compare/python-v0.3.0...python-v0.4.0) - 2026-10-17

### Added

- read decimals from Python ([#93](https://github.com/refixhq/refix/pull/93))

## [0.3.0](https://github.com/refixhq/refix/compare/python-v0.2.2...python-v0.3.0) - 2026-10-11

### Added

- publish the Python package as refix ([#89](https://github.com/refixhq/refix/pull/89))

## [0.2.2](https://github.com/refixhq/refix/compare/python-v0.2.1...python-v0.2.2) - 2026-10-10

### Other

- give each package its own README ([#87](https://github.com/refixhq/refix/pull/87))

## [0.2.1](https://github.com/refixhq/refix/compare/python-v0.2.0...python-v0.2.1) - 2026-10-10

### Other

- re-release dependents only on breaking runtime releases ([#83](https://github.com/refixhq/refix/pull/83))

## [0.2.0](https://github.com/refixhq/refix/compare/python-v0.1.0...python-v0.2.0) - 2026-10-08

### Added

- generate header and trailer views ([#73](https://github.com/refixhq/refix/pull/73))
- generate Python groups ([#68](https://github.com/refixhq/refix/pull/68))
- read groups from Python ([#67](https://github.com/refixhq/refix/pull/67))
- generate typed Python messages ([#65](https://github.com/refixhq/refix/pull/65))
- read typed field values from Python ([#63](https://github.com/refixhq/refix/pull/63))

### Other

- introduce a Tag newtype for FIX tag numbers ([#52](https://github.com/refixhq/refix/pull/52))
- add ruff for automated linting and formatting ([#35](https://github.com/refixhq/refix/pull/35))
