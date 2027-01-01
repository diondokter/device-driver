## Changelog

### Unreleased

#### Language

- Added repeats to buffers. This adds a new generic parameter to buffer operations and is thus technically breaking. But naming any operation is unintended use, and so it's released as a minor update.
- Specifying strides on repeats is now often optional.  
  These syntaxes are now legal (and mean the same thing): `[2 stride _]` or `[2]`.  
  When stride is not specified, the stride will be calculated as follows:
  - Register, if address mode is `indexed`: 1
  - Register, if address mode is `mapped`: size of fieldset
  - Command & buffer: 1
  - field: size of field
  - Registers (without address mode set) or blocks don't support auto strides

#### Diagnostics

- CLI now reports the number of emitted errors, warnings and other diagnostics
- Added warnings for unused address properties. This happens when you have a `register-address-type` specified, but there's no register for it to apply for
- Fix patch suggestion for SizeBytesTooLarge error
- Field bit overlap warning now takes into account it's possible for fields to overlap with themselves due to repeats with strides smaller than the field size
- Changed field bitoverlap warning to use the new DDSL syntax

#### LSP

- Added an LSP hover over for addressed. If the object is repeated, you'll get an overview of all the addresses it occupies (can be multiple due to repeats)
- Rendered fieldsets in LSP hover now use hex for the (base) value instead of decimal
- Fixed panic in LSP hover when a conversion type is not defined inline
- Added field length and fieldset size bits to LSP hover for fields and fieldsets respectively

#### Generated code & runtime

- Improved fieldset defmt::Format impl. It used to emit multiple writes (2 + num fields), but now the full fieldset is written in one `write!` call.
- The code that does field loads and stores on fieldsets has been further optimized. It should be more performant and might save you multiple kilobytes of flash

#### Other

- The playground now works in non-quirks mode
- Playground now has an input timeout so we're not recompiling on every keypress
- Externs can now only be 512MB size-bits max
- Improved internal error messages
- Added some parser recovery
  - The parser can deal with some missing comma's better
  - When something fails in parsing a node body, only that body is skipped instead of the whole manifest.
  This can lead to some weird error messages at times, but it's better than it was.

### 2.2.0 (21-10-26)

- Added LSP support, enabled by default in the cli under the `lsp` command
  - Best used with the new [vscode extension](https://marketplace.visualstudio.com/items?itemName=diondokter.device-driver)
- Fixed code generation for enums where converting from a base type would ignore the default variant in the presence of a catch-all variant
  - When both are present, the catch-all should be used as fallback.
  - But when a variant exactly matches the default, that should still be used instead of falling through to the catch-all
- The timings output is a little more complete now
- Flattened the AST and MIR
  - This was a large internal change to enable building the LSP
  - Please open an issue if you find any regression

### 2.1.1 (24-08-26)

- Added defmt::Format derives for generated devices/blocks
- Sped up two MIR passes significantly, making the compiler 4.5x faster when compiling a manifest with 8192 externs
  - Also fixed internal Hash and and PartialEq implementations for identifiers so they're no longer breaking the rules
- Fixed field repeats. They were accidentally providing exclusive ranges to the load and store functions while inclusive is required

### 2.1.0 (24-08-26)

- Added optional `address-offset` to `device` so you can have a global offset
- Removed the mention of the rust compiler version from the preamble to make the generated code easier to reproduce

### 2.0.0 (21-08-26)

This release should feel familiar to v1 users, and yet lay the foundations of [lots to come](https://device-driver.com/book/v2/intro.html#future-plans).

There's a [tutorial](https://device-driver.com/book/v2/tutorial-ym3812.html) the introduces the toolkit and the new language.

#### Headline changes

- Introduced [DDSL](https://device-driver.com/book/v2/language.html), the Device-Driver Specification Language, a simple custom language to specify your driver with
  - Removed the old formats (JSON, YAML, TOML, DSL)
- Created a [migration guide](https://device-driver.com/book/migration-v2.html) and tool to help convert a v1 driver to v2
- The cli has been renamed to `ddc` and the [args](https://device-driver.com/book/v2/compilation.html) have been rebuilt from the ground up
- A website has been created that also hosts the book and an online playground: [device-driver.com](https://device-driver.com)

#### Driver model changes

- [Fieldsets](https://device-driver.com/book/v2/language-fieldset.html) & [enums](https://device-driver.com/book/v2/language-enum.html) are proper objects, and handled the same as any other object
- Repeats can use enums as the index now
- The driver specification is fully self contained now. All type references must exist. To support extern types, a new [`extern`](https://device-driver.com/book/v2/language-extern.html) object has been added
- Object names are more strict and have defined [namespacing](https://device-driver.com/book/v2/language.html#namespacing)
- Fieldsets now have a size in bytes and no longer in bits. This means non-multiple of 8 sizes are no longer supported
- Bit order has been removed due to its complexity and low use. Everything is now always LSB0
- Fields can be repeated now
- A manifest can contain multiple devices

#### API changes

- The `read_all_registers` API has been removed
- Repeat indexing is now done on the read/write/modify methods instead of on the register methods
- [Bulk operations](https://device-driver.com/book/v2/runtime-rust.html#bulk-operations) have been added. This requires the `register-address-mode` config to be set
- Slightly changed the interface traits. All have a base trait for the error type and the address type and the functions no longer have a size-bits parameter, but gained a metadata parameter
- Interfaces have a blanket impl for `&mut T` where T impls that interface
- Command dispatches now use explicit names instead of being overloaded

### 1.0.9 (29-04-26)

- Fixed panic when using an integer reset value on a register larger than 128 bits. Now you get an error telling you to specify the reset value as an array.

### 1.0.8 (06-03-25)

- Removed KDL-gen since v2 isn't going to use KDL anymore
- Output formatting now happens with prettyplease again instead of rustfmt
  - Rustfmt would give issues when not installed. This isn't an issue for normal desktop use, but can cause trouble in CI

### 1.0.7 (30-07-25)

- Fix a compilation time explosion issue. The generated `read_all_registers` functions have been simplified.
  On devices with many registers, the async variant would explode in compilation time because of the many awaits.
  The callback name parameter now doesn't include the index anymore for repeated registers.
  https://github.com/rust-lang/rust/issues/144635

### 1.0.6 (18-06-25)

- Fixed regression introduced in 1.0.3 where signed integers were not sign-extended
  and would thus be positive instead of their intended two's-complement negative.

### 1.0.5 (12-06-25)

- Backend code generation switched from quote/syn to askama
- Fixed cfg gates on fields (didn't compile before)
- Fixed WO fields (would cause a compile error in generated code)
- Fixed docstring generation so we don't need to worry about escaping characters
- CLI: When no output file is provided, the output is printed to stdout instead
- CLI: No longer panics when unexpected error output is processed
- Error messages now more consistently use backticks (`) instead of various other quoting characters like (') and (")
- CLI: Added a new generation option. It defaults to Rust, but can now also be used to generate a KDL manifest
  - There's no way to use KDL yet, so this is purely a preview feature and the format might change in the future.
  - In the future this can be used to convert existing specs into KDL.
  - Possibly eventually this can be used to generate C code instead of Rust

### 1.0.4 (28-02-25)

- The driver name input is now a bit less strict about what 'PascalCase' means
  - It now also gives a value based on the input that would be accepted
- Update to edition 2024

### 1.0.3 (08-02-25)

- *(Technically breaking)*: removed the `pub use bitvec;` in the root of the crate.
  - It was an oversight to have that still there without `#[doc(hidden)]`
  - There was no reason for anyone to use it
  - Nothing publicly on github is using it
  - So we're doing 'scream testing'. If this impacts you, message me! I'll yank the release immediately
- Replaced bitvec with custom logic
  - Bitvec doesn't compile for Xtensa arch due to it being unmaintained
  - Custom logic is smaller and saves program size

### 1.0.2 (03-01-25)

- Add more docs to generated code so it passes the `missing_docs` lint

### 1.0.1 (02-01-25)

- Make defmt impls for fieldsets a bit more efficient by using type hints
- Fixed cfg problem in the `read_all_registers` function

### 1.0.0 (28-12-24)

- Enforce PascalCase for device name
- Improve CLI error display

### 1.0.0-rc.1 (29-11-24)

- *Breaking*: Generated fieldsets are now put in a `field_sets` module.
  - Type conversion paths now get `super::` prepended unless they start with `::` or `crate`
- Fixed some broken links
- Made clarifications in the book

### 1.0.0-rc.0 (10-11-24)

- *Breaking*: A lot, complete rewrite
  - Generated fields now use chiptool/embassy-style code
    - Getters have no prefix
    - Setters use `set_` as the prefix
  - Added a global config
    - Address types are now put in there
    - Option to provide defaults for memory ordering
    - Provides a way to change the name normalization options
  - Generated code no longer depends on `num_enum`
  - No more `R` and `W` structs. Everything is done on the main generated fieldset.
  - Formalized blocks
  - Added refs
  - Added repeats
  - Added many analysis steps to reduce the chance of mistakes
  - Fixed memory ordering oddities
  - Added toml support
  - Added an optional CLI to pregenerate the driver instead of using the macros
  - Split the interface from the driver
  - Type conversions are strict by default now, but generated enums are also more likely to qualify
  - Added optional defmt generation
  - Added an option to read all registers of a device (for debugging purposes)
  - All object types (register, command, buffer, block and ref) can now be mixed
    - In yaml and json, this changes the structure a bit and every object must have an extra `type` field to denote its object type

And more! Read the book linked in the readme to find all documentation.

### 0.7.0 (22-08-24)

- *Breaking*: Improved the API for dispatching commands
- Added buffer support
- Added strict mode conversion. This makes the types require `From<primitive>` instead of `TryFrom<primitive>`.
  But reading the register field is then not a result.
- Added byte order option to registers so they can be read and stored as little endian. (When not specified, it still defaults to big endian)
- Added BitAnd, BitOr and BitXor on the register structs. It's not as consistent as I'd like, but it'll be fixed in the next version hopefully.
- Added support for register blocks

### 0.6.0 (26-05-24)

- *Breaking*: Renamed the macros so they don't include the word 'register'
- Added a way to define commands

### 0.5.3 (08-01-24)

- Improved readme with hard links and more explanations
- Generated device register functions are now also documented

### 0.5.2 (08-01-24)

- Async read and modify worked with registers instead of their read and write types

### 0.5.1 (08-01-24)

- Removed accidental dependency that forced std

### 0.5.0 (07-01-24)

- *Breaking*: Built up the crate from the ground up again.
  Now more dependent on the type-system and all macros are proc-macros.
  This makes it a whole lot more maintainable and expandable.
- New register trait
- New device trait
- Almost all old features still supported

### 0.4.1 (13-12-22)
- Accidentally left the async flag on by default for 0.4.0 which caused it not to compile on stable.
### 0.4.0 (13-12-22) (yanked)
- Added async support for the register interfaces. Use the `async` feature flag to activate it.
  When you do, you will have access to the `ll::register_async` module that will generate async code for you.
- Updated dependencies (mainly bitvec to 1.0, which makes this release a technically breaking change)

### 0.3.1 (22-12-21)
- Added docs to low level error ([#14](https://github.com/diondokter/device-driver/pull/10))
### 0.3.0 (02-05-21)
- Added better `Debug` impls to all register `R` that prints the raw value in hex.
  There's now also the option (`#[generate(Debug)]`) to get an even better `Debug` impl that also prints out all the fields,
  but does require all fields to impl `Debug` themselves.
  See ([#10](https://github.com/diondokter/device-driver/pull/10)) to see how it works.
### 0.2.0 (19-04-21)
- All user interaction with a 'W' is now through &mut instead of directly to support more kinds of code structuring ([#7](https://github.com/diondokter/device-driver/pull/7))
### 0.1.0 (28-09-20)
- Original release
