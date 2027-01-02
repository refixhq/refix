# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0](https://github.com/refixhq/refix/compare/refix-cli-v0.3.6...refix-cli-v0.4.0) - 2026-12-28

### Added

- *(codegen)* [**breaking**] remove from_raw from the message types ([#287](https://github.com/refixhq/refix/pull/287))

## [0.3.6](https://github.com/refixhq/refix/compare/refix-cli-v0.3.5...refix-cli-v0.3.6) - 2026-12-27

### Other

- say what works today instead of warning about it ([#284](https://github.com/refixhq/refix/pull/284))

## [0.3.5](https://github.com/refixhq/refix/compare/refix-cli-v0.3.4...refix-cli-v0.3.5) - 2026-12-22

### Other

- update Cargo.lock dependencies

## [0.3.4](https://github.com/refixhq/refix/compare/refix-cli-v0.3.3...refix-cli-v0.3.4) - 2026-12-22

### Other

- update Cargo.lock dependencies

## [0.3.3](https://github.com/refixhq/refix/compare/refix-cli-v0.3.2...refix-cli-v0.3.3) - 2026-12-10

### Other

- updated the following local packages: refix-codegen

## [0.3.2](https://github.com/refixhq/refix/compare/refix-cli-v0.3.1...refix-cli-v0.3.2) - 2026-12-08

### Other

- updated the following local packages: refix-codegen

## [0.3.1](https://github.com/refixhq/refix/compare/refix-cli-v0.3.0...refix-cli-v0.3.1) - 2026-12-01

### Other

- update Cargo.lock dependencies

## [0.3.0](https://github.com/refixhq/refix/compare/refix-cli-v0.2.8...refix-cli-v0.3.0) - 2026-11-25

### Added

- *(codegen)* [**breaking**] write a Rust module tree with a file per message and component ([#204](https://github.com/refixhq/refix/pull/204))
- *(codegen)* [**breaking**] write a Python package with a module per message and component ([#203](https://github.com/refixhq/refix/pull/203))

## [0.2.8](https://github.com/refixhq/refix/compare/refix-cli-v0.2.7...refix-cli-v0.2.8) - 2026-11-21

### Other

- update Cargo.lock dependencies

## [0.2.7](https://github.com/refixhq/refix/compare/refix-cli-v0.2.6...refix-cli-v0.2.7) - 2026-11-17

### Added

- generate FIX 5.0 messages with their transport dictionary ([#168](https://github.com/refixhq/refix/pull/168))

## [0.2.6](https://github.com/refixhq/refix/compare/refix-cli-v0.2.5...refix-cli-v0.2.6) - 2026-11-17

### Other

- update Cargo.lock dependencies

## [0.2.5](https://github.com/refixhq/refix/compare/refix-cli-v0.2.4...refix-cli-v0.2.5) - 2026-11-17

### Other

- bump refix-cli to 0.2.5 ([#162](https://github.com/refixhq/refix/pull/162))

## [0.2.4](https://github.com/refixhq/refix/compare/refix-cli-v0.2.3...refix-cli-v0.2.4) - 2026-11-16

### Other

- say FIX protocol in the package descriptions ([#158](https://github.com/refixhq/refix/pull/158))

## [0.2.3](https://github.com/refixhq/refix/compare/refix-cli-v0.2.2...refix-cli-v0.2.3) - 2026-11-16

### Other

- bump refix-cli to 0.2.3 ([#153](https://github.com/refixhq/refix/pull/153))

## [0.2.2](https://github.com/refixhq/refix/compare/refix-cli-v0.2.1...refix-cli-v0.2.2) - 2026-11-16

### Other

- point the packages at refix.dev ([#148](https://github.com/refixhq/refix/pull/148))
- declare the minimum Rust version ([#145](https://github.com/refixhq/refix/pull/145))
- document the refix crate ([#142](https://github.com/refixhq/refix/pull/142))

## [0.2.1](https://github.com/refixhq/refix/compare/refix-cli-v0.2.0...refix-cli-v0.2.1) - 2026-11-13

### Other

- updated the following local packages: refix-dictionary, refix-codegen

## [0.2.0](https://github.com/refixhq/refix/compare/refix-cli-v0.1.3...refix-cli-v0.2.0) - 2026-11-02

### Other

- updated the following local packages: refix-codegen, refix-dictionary

## [0.1.3](https://github.com/refixhq/refix/compare/refix-cli-v0.1.2...refix-cli-v0.1.3) - 2026-11-01

### Changed

- generates typed accessors with refix-codegen 0.2, so regenerating renames accessors as its changelog lists, and warns about each field it reads raw

## [0.1.2](https://github.com/refixhq/refix/compare/refix-cli-v0.1.1...refix-cli-v0.1.2) - 2026-10-11

### Added

- publish the Python package as refix ([#89](https://github.com/refixhq/refix/pull/89))

## [0.1.1](https://github.com/refixhq/refix/compare/refix-cli-v0.1.0...refix-cli-v0.1.1) - 2026-10-10

### Other

- give each package its own README ([#87](https://github.com/refixhq/refix/pull/87))

## [0.1.0](https://github.com/refixhq/refix/releases/tag/refix-cli-v0.1.0) - 2026-10-10

### Added

- publish the refix CLI ([#84](https://github.com/refixhq/refix/pull/84))
- settle name clashes so every dictionary generates ([#71](https://github.com/refixhq/refix/pull/71))
- generate typed Python messages ([#65](https://github.com/refixhq/refix/pull/65))
- add the refix CLI and split out the Rust backend ([#64](https://github.com/refixhq/refix/pull/64))
- first pass the the README
- initial commit with placeholder README.md

### Other

- add codecov badge ([#24](https://github.com/refixhq/refix/pull/24))
- add badges to readme ([#23](https://github.com/refixhq/refix/pull/23))
- add license files ([#22](https://github.com/refixhq/refix/pull/22))
