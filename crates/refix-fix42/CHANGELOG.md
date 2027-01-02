# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.12.1](https://github.com/refixhq/refix/compare/refix-fix42-v0.12.0...refix-fix42-v0.12.1) - 2027-01-02

### Other

- updated the following local packages: refix-message

## [0.12.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.11.0...refix-fix42-v0.12.0) - 2026-12-28

### Added

- *(message)* [**breaking**] refuse a field that is set twice ([#288](https://github.com/refixhq/refix/pull/288))
- *(codegen)* [**breaking**] remove from_raw from the message types ([#287](https://github.com/refixhq/refix/pull/287))

## [0.11.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.10.0...refix-fix42-v0.11.0) - 2026-12-27

### Other

- say what works today instead of warning about it ([#284](https://github.com/refixhq/refix/pull/284))
- describe building typed messages in Rust everywhere ([#281](https://github.com/refixhq/refix/pull/281))

## [0.10.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.9.0...refix-fix42-v0.10.0) - 2026-12-22

### Added

- *(codegen)* [**breaking**] take an integer where a decimal is given ([#280](https://github.com/refixhq/refix/pull/280))
- *(codegen)* copy a component into a message being built ([#278](https://github.com/refixhq/refix/pull/278))

## [0.9.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.8.0...refix-fix42-v0.9.0) - 2026-12-22

### Added

- *(codegen)* give a generated message its header keyword ([#273](https://github.com/refixhq/refix/pull/273))

## [0.8.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.7.0...refix-fix42-v0.8.0) - 2026-12-22

### Added

- *(codegen)* give a built message its header fields ([#271](https://github.com/refixhq/refix/pull/271))
- *(codegen)* [**breaking**] build groups ([#270](https://github.com/refixhq/refix/pull/270))
- *(codegen)* [**breaking**] build a message with a staged builder ([#268](https://github.com/refixhq/refix/pull/268))
- *(message)* [**breaking**] frame a typed message ([#266](https://github.com/refixhq/refix/pull/266))
- *(session)* [**breaking**] send a typed message ([#265](https://github.com/refixhq/refix/pull/265))

## [0.7.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.6.0...refix-fix42-v0.7.0) - 2026-12-11

### Added

- *(codegen)* generate typed constructors in Python ([#253](https://github.com/refixhq/refix/pull/253))
- *(codegen)* mark data lengths in Python ([#251](https://github.com/refixhq/refix/pull/251))

## [0.6.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.5.0...refix-fix42-v0.6.0) - 2026-12-10

### Added

- [**breaking**] require an optional field where it is read ([#240](https://github.com/refixhq/refix/pull/240))
- [**breaking**] generate required and unsigned reads for Python ([#237](https://github.com/refixhq/refix/pull/237))

## [0.5.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.4.2...refix-fix42-v0.5.0) - 2026-12-08

### Added

- [**breaking**] read counts, lengths and sequence numbers as unsigned ([#234](https://github.com/refixhq/refix/pull/234))
- [**breaking**] return the value of a required field ([#233](https://github.com/refixhq/refix/pull/233))
- [**breaking**] say whether a field is missing or invalid ([#231](https://github.com/refixhq/refix/pull/231))

## [0.4.2](https://github.com/refixhq/refix/compare/refix-fix42-v0.4.1...refix-fix42-v0.4.2) - 2026-12-01

### Other

- updated the following local packages: refix-message

## [0.4.1](https://github.com/refixhq/refix/compare/refix-fix42-v0.4.0...refix-fix42-v0.4.1) - 2026-11-28

### Other

- updated the following local packages: refix-message

## [0.4.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.3.0...refix-fix42-v0.4.0) - 2026-11-25

### Added

- *(codegen)* [**breaking**] write a Rust module tree with a file per message and component ([#204](https://github.com/refixhq/refix/pull/204))
- *(codegen)* [**breaking**] write a Python package with a module per message and component ([#203](https://github.com/refixhq/refix/pull/203))
- *(codegen)* generate a warm-up function in Rust ([#202](https://github.com/refixhq/refix/pull/202))
- *(codegen)* [**breaking**] keep known tags private in Rust ([#199](https://github.com/refixhq/refix/pull/199))
- *(codegen)* print the own fields of a header, trailer or group instance in Rust ([#195](https://github.com/refixhq/refix/pull/195))
- *(codegen)* [**breaking**] wrap received messages with from_raw in Python ([#193](https://github.com/refixhq/refix/pull/193))
- *(codegen)* [**breaking**] make a group's class its component in Python ([#192](https://github.com/refixhq/refix/pull/192))
- *(codegen)* [**breaking**] make a group's type its component in Rust ([#189](https://github.com/refixhq/refix/pull/189))

### Fixed

- declare the refix-message version the stock crates need ([#207](https://github.com/refixhq/refix/pull/207))

### Other

- remove the generated files of the stock crates from git ([#205](https://github.com/refixhq/refix/pull/205))
- *(codegen)* build known tags from each component in Rust ([#201](https://github.com/refixhq/refix/pull/201))

## [0.3.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.2.0...refix-fix42-v0.3.0) - 2026-11-21

### Added

- *(codegen)* [**breaking**] generate Python accessors as declarations ([#183](https://github.com/refixhq/refix/pull/183))

## [0.2.0](https://github.com/refixhq/refix/compare/refix-fix42-v0.1.0...refix-fix42-v0.2.0) - 2026-11-20

### Added

- *(codegen)* check the runtime version in generated Python ([#181](https://github.com/refixhq/refix/pull/181))

## [0.1.0](https://github.com/refixhq/refix/releases/tag/refix-fix42-v0.1.0) - 2026-11-17

### Added

- add stock FIX 4.2 packages ([#163](https://github.com/refixhq/refix/pull/163))
