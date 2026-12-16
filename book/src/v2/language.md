# Language

Device-driver uses a simple, custom, declarative language called DDSL (device-driver specification language).
It consists of only a few building blocks: Nodes, properties and expressions.

## Node

The [node](./language-tokens_ast.html#node) is the foundation. A ddsl file must have one root node and everything else must be defined in it. A node defines an object and in many cases these terms are interchangeable. (It's a node in the AST and an object in the MIR)

Nodes have a node type and a name. Additionally a node may have a [repeat](#repeats) specifier, ['short' properties](./language-tokens_ast.html#simple-expression) and a [type specifier](./language-tokens_ast.html#type-specifier) outside of the node body and ['long' properties](language-tokens_ast.html#property) and subnodes in the [node body](./language-tokens_ast.html#node-body).

```ddsl
type name[repeat] <expressions> -> <type specifier> {
    // Inside the curly's is the node body

    // Long properties are named expressions
    long-property-name: <expression>,

    subnode-type subnode-name // ...
}
```

The node type determines the final shape of the node that's accepted.
There are a couple of defined node types:

- [Manifest](./language-manifest.md)
- [Device](./language-device.md)
- [Block](./language-block.md)
- [Register](./language-register.md)
- [Command](./language-command.md)
- [Buffer](./language-buffer.md)
- [Fieldset](./language-fieldset.md)
- [Enum](./language-enum.md)
- [Extern](./language-extern.md)
- [Field](./language-field.md)

Any node type not on this list is rejected by the compiler.

## Properties

Properties come in two forms: 'short' and 'long'.

### Short

Short properties are anonymous [(simple) expressions](./language-tokens_ast.html#simple-expression) that appear between the node name and the type specifier, outside the node body. This makes them limited as the type of the expression determines what they mean.

In practice, short properties are mostly used for fields where compact notation is important.

### Long

A [long property](./language-tokens_ast.html#property) is a named expression in the node body. The name and the expression are separated by a colon. They need to be written before any subnode in a node body.

The name of the property determines what the expression is used for. For all node types except enums, the name must match one of the defined properties for that node type. In enums, however, properties are used to define the enum variants and can take any name.

## Namespacing

In DDSL there's one global namespace that all* objects are part of. However, not all names will clash.

There are two buckets a name can be categorized into:
- Operation
- Type

An operation is something that's *done* with a driver. Every operation becomes a method you can call on a device/block.

Meanwhile a type is a data definition or collection of operations and these become structs and enums in the generated code.

As an example, a register "Foo" is allowed to define a fieldset "Foo". The register is an operation and the fieldset is a type.

Operations:
- Manifest
- Block
- Register
- Command
- Buffer

Types:
- Manifest
- Device
- Block
- Fieldset
- Enum
- Extern

Notice how manifests and blocks are part of both.

*: Enum variants and fields are sort of objects, but they are namespaced within their local defining enum/fieldset.

## Formatting style guide

We stick close to Rust's style guide. On its face that means:
- Indent with 4 space characters
- A node with a body opens the `{` on the same line as the start of the node (so not on a separate line)
- Use trailing comma's everywhere
- Add a blank line to separate items that are distinct
  - For example, between the node properties and the subnodes
- If you want to document an inline type definition, insert a newline before the subnode and increment the indent. For example:
  ```ddsl
  field foo 0 -> _ as try
      /// Comments
      enum Foo {
          A: _
      },
  field bar 1,
  ```

There is no formatter yet to do this for you.

## Repeats

Some object can be repeated, namely:
- Blocks
- Registers
- Commands
- Buffers
- Fields

With a repeat, you specify that the exact same object exists multiple times at different addresses.

Example:
```ddsl
buffer foo[3 stride 2] {
    address: 10,
}
```

Here we've specified a buffer `foo`, that's repeated 3 times with a stride of 2.
This means we've got these addresses for `foo`:
- `foo[0]` = 10
- `foo[1]` = 12
- `foo[2]` = 14

The address calculation is as follows: `address = base_address + (index * stride)`.
The stride may be negative, but it may not be zero.

Instead of specifying a repeat count, you may also use an enum:
```ddsl
enum Bar {
    A: 2,
    B: 3,
},

buffer foo[Bar stride 2] {
    address: 10,
}
```

The calculation is still the same, which leads us to these addresses for `foo`:
- `foo[A]` = 14
- `foo[B]` = 16

In many cases you can omit the stride specification. When you do, the stride will be calculated from context.
These are equivalent: `[3 stride _]` & `[3]`.

The auto stride will be calculated as follows:
  - Register, if address mode is `indexed`: 1
  - Register, if address mode is `mapped`: size of fieldset
  - Command & buffer: 1
  - field: size of field
  - Registers (without address mode set) or blocks don't support auto strides

See the exact syntax rules [here](./language-tokens_ast.html#repeat).
