# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.11.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.10.1...refix-dictionary-v0.11.0) - 2026-12-28

### Other

- updated the following local packages: refix-message

## [0.10.1](https://github.com/refixhq/refix/compare/refix-dictionary-v0.10.0...refix-dictionary-v0.10.1) - 2026-12-27

### Other

- say what works today instead of warning about it ([#284](https://github.com/refixhq/refix/pull/284))

## [0.10.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.9.0...refix-dictionary-v0.10.0) - 2026-12-22

### Other

- updated the following local packages: refix-message

## [0.9.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.8.1...refix-dictionary-v0.9.0) - 2026-12-22

### Fixed

- *(dictionary)* [**breaking**] keep a component's fields as declared ([#269](https://github.com/refixhq/refix/pull/269))

## [0.8.1](https://github.com/refixhq/refix/compare/refix-dictionary-v0.8.0...refix-dictionary-v0.8.1) - 2026-12-10

### Other

- updated the following local packages: refix-message

## [0.8.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.7.0...refix-dictionary-v0.8.0) - 2026-12-08

### Other

- updated the following local packages: refix-message

## [0.7.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.6.0...refix-dictionary-v0.7.0) - 2026-11-25

### Added

- [**breaking**] reject a tag listed inside a group and outside it ([#196](https://github.com/refixhq/refix/pull/196))
- [**breaking**] keep a field that a scope and its component both list ([#194](https://github.com/refixhq/refix/pull/194))
- [**breaking**] keep components that carry fields in the resolved dictionary ([#185](https://github.com/refixhq/refix/pull/185))

## [0.6.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.5.2...refix-dictionary-v0.6.0) - 2026-11-17

### Added

- generate FIX 5.0 messages with their transport dictionary ([#168](https://github.com/refixhq/refix/pull/168))

## [0.5.2](https://github.com/refixhq/refix/compare/refix-dictionary-v0.5.1...refix-dictionary-v0.5.2) - 2026-11-17

### Added

- add stock FIX 4.2 packages ([#163](https://github.com/refixhq/refix/pull/163))

## [0.5.1](https://github.com/refixhq/refix/compare/refix-dictionary-v0.5.0...refix-dictionary-v0.5.1) - 2026-11-16

### Other

- say FIX protocol in the package descriptions ([#158](https://github.com/refixhq/refix/pull/158))

## [0.5.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.4.0...refix-dictionary-v0.5.0) - 2026-11-16

### Added

- [**breaking**] move the authored dictionary types under spec ([#143](https://github.com/refixhq/refix/pull/143))

### Other

- point the packages at refix.dev ([#148](https://github.com/refixhq/refix/pull/148))
- declare the minimum Rust version ([#145](https://github.com/refixhq/refix/pull/145))

## [0.4.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.3.0...refix-dictionary-v0.4.0) - 2026-11-13

### Added

- [**breaking**] read venue dictionaries with warnings instead of errors ([#128](https://github.com/refixhq/refix/pull/128))

### Fixed

- escape MsgType in generated code ([#123](https://github.com/refixhq/refix/pull/123))

## [0.3.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.2.0...refix-dictionary-v0.3.0) - 2026-11-02

### Added

- link each data field to its length field in the dictionary ([#119](https://github.com/refixhq/refix/pull/119))
- reject dictionaries where two messages share a MsgType ([#116](https://github.com/refixhq/refix/pull/116))

## [0.2.0](https://github.com/refixhq/refix/compare/refix-dictionary-v0.1.1...refix-dictionary-v0.2.0) - 2026-11-01

### Added

- read DATA as bytes and warn on uninterpreted types in generated code ([#108](https://github.com/refixhq/refix/pull/108))
- model every QuickFIX data type ([#95](https://github.com/refixhq/refix/pull/95))

### Changed

- `DataType` has a variant for every QuickFIX type, so types such as `PRICE` and `UTCTIMESTAMP` no longer parse as `Other`

## [0.1.1](https://github.com/refixhq/refix/compare/refix-dictionary-v0.1.0...refix-dictionary-v0.1.1) - 2026-10-10

### Other

- give each package its own README ([#87](https://github.com/refixhq/refix/pull/87))

## [0.1.0](https://github.com/refixhq/refix/releases/tag/refix-dictionary-v0.1.0) - 2026-10-10

### Added

- publish the refix CLI ([#84](https://github.com/refixhq/refix/pull/84))
- add the stock FIX44 packages ([#75](https://github.com/refixhq/refix/pull/75))
- model the header and trailer in the dictionary ([#72](https://github.com/refixhq/refix/pull/72))
- settle name clashes so every dictionary generates ([#71](https://github.com/refixhq/refix/pull/71))
- report name clashes in generated code ([#70](https://github.com/refixhq/refix/pull/70))
- type generated enums by their field's FIX type ([#62](https://github.com/refixhq/refix/pull/62))
- record where repeating groups are declared ([#58](https://github.com/refixhq/refix/pull/58))
- walk repeating groups over raw messages ([#57](https://github.com/refixhq/refix/pull/57))
- model repeating groups in the dictionary ([#56](https://github.com/refixhq/refix/pull/56))
- resolve specs into validated dictionaries ([#51](https://github.com/refixhq/refix/pull/51))
- model components in dictionaries and implement quickfix parsing ([#49](https://github.com/refixhq/refix/pull/49))
- support enum values in data dictionaries ([#45](https://github.com/refixhq/refix/pull/45))
- add Display implementations for errors and warnings ([#40](https://github.com/refixhq/refix/pull/40))
- turn duplicate field definitions into a clear error ([#39](https://github.com/refixhq/refix/pull/39))
- implement parsing of message and field definitions ([#38](https://github.com/refixhq/refix/pull/38))
- initial code for parsing QuickFIX XMLs into dictionaries ([#37](https://github.com/refixhq/refix/pull/37))
- scaffold the refix-dictionary crate ([#36](https://github.com/refixhq/refix/pull/36))
- first pass the the README
- initial commit with placeholder README.md

### Other

- restructure the dictionary resolver ([#55](https://github.com/refixhq/refix/pull/55))
- add typed indices to the dictionary resolver ([#54](https://github.com/refixhq/refix/pull/54))
- use the Tag newtype in the dictionary ([#53](https://github.com/refixhq/refix/pull/53))
- rename Dictionary to Spec ([#50](https://github.com/refixhq/refix/pull/50))
- add doc comments for dictionary and quickfix types ([#41](https://github.com/refixhq/refix/pull/41))
- add codecov badge ([#24](https://github.com/refixhq/refix/pull/24))
- add badges to readme ([#23](https://github.com/refixhq/refix/pull/23))
- add license files ([#22](https://github.com/refixhq/refix/pull/22))
