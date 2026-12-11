use std::num::NonZeroU32;

use crate::DeviceDriverV1Format;
use dd_v1_convert_case::Boundary;
use device_driver_common::{
    interner::StrExt,
    span::{Span, SpanExt},
    specifiers::{Access, BaseType, ByteOrder, Integer, Stride},
};
use device_driver_diagnostics::{DynError, ResultExt};
use device_driver_generation::mir::{
    Access as V1Access, BaseType as V1BaseType, BitOrder, Block, Buffer, ByteOrder as V1ByteOrder,
    Command, Enum, Field, FieldConversion, Integer as V1Integer, Object, ObjectOverride, RefObject,
    Register, Repeat as V1Repeat,
};
use device_driver_parser::{
    Ast, AstArena, Expression, Ident, Node, NodeId, Property, Repeat, RepeatSource, TypeConversion,
    TypeSpecifier,
};
use itertools::Itertools;

pub fn convert(source: &str, sub_format: DeviceDriverV1Format) -> Result<String, DynError> {
    let device_mir = match sub_format {
        DeviceDriverV1Format::DSL => device_driver_generation::_private_transform_dsl_mir(
            source
                .parse()
                .map_err(DynError::new)
                .with_message(|| "parsing source into tokenstream")?,
        )
        .into_dyn_result(),
        DeviceDriverV1Format::YAML => {
            device_driver_generation::_private_transform_yaml_mir(source).map_err(DynError::new)
        }
        DeviceDriverV1Format::JSON => {
            device_driver_generation::_private_transform_json_mir(source).map_err(DynError::new)
        }
        DeviceDriverV1Format::TOML => {
            device_driver_generation::_private_transform_toml_mir(source).map_err(DynError::new)
        }
    }
    .with_message(|| "transforming source into v1 mir")?;

    let mut arena = AstArena::default();

    let ddsl_root = Node {
        doc_comments: Vec::new(),
        node_type: Ident::new_no_span("device".intern()),
        name: Ident::new_no_span(device_mir.name.as_deref().unwrap_or("Device").intern()),
        repeat: None,
        type_specifier: None,
        short_properties: Vec::new(),
        properties: [
            device_mir
                .global_config
                .default_byte_order
                .map(|val| Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("default-byte-order".intern()),
                    expression: Expression::ByteOrder(convert_byte_order(val)).with_dummy_span(),
                }),
            device_mir
                .global_config
                .register_address_type
                .map(|val| Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("register-address-type".intern()),
                    expression: Expression::Integer(convert_integer(val)).with_dummy_span(),
                }),
            device_mir
                .global_config
                .command_address_type
                .map(|val| Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("command-address-type".intern()),
                    expression: Expression::Integer(convert_integer(val)).with_dummy_span(),
                }),
            device_mir
                .global_config
                .buffer_address_type
                .map(|val| Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("buffer-address-type".intern()),
                    expression: Expression::Integer(convert_integer(val)).with_dummy_span(),
                }),
            Some(Property {
                doc_comments: Vec::new(),
                name: Ident::new_no_span("word-boundaries".intern()),
                expression: Expression::String(
                    device_mir
                        .global_config
                        .name_word_boundaries
                        .iter()
                        .map(convert_boundary)
                        .join(":")
                        .intern(),
                )
                .with_dummy_span(),
            }),
            Some(Property {
                doc_comments: Vec::new(),
                name: Ident::new_no_span("default-access".intern()),
                expression: Expression::Access(Access::RW).with_dummy_span(),
            }),
        ]
        .into_iter()
        .flatten()
        .map(SpanExt::with_dummy_span)
        .collect(),
        sub_nodes: device_mir
            .objects
            .iter()
            .map(|o| {
                convert_object(o, &device_mir.objects, &mut arena)
                    .with_message(|| format!("converting object `{}`", object_name(o)))
            })
            .collect::<Result<Vec<_>, _>>()?,
        body_span: None,
        span: Span::dummy(),
    };

    Ok(ddsl_root.to_string_formatted(&Ast::new(None, arena, Span::dummy())))
}

fn convert_integer(value: V1Integer) -> Integer {
    match value {
        V1Integer::U8 => Integer::U8,
        V1Integer::U16 => Integer::U16,
        V1Integer::U32 => Integer::U32,
        V1Integer::I8 => Integer::I8,
        V1Integer::I16 => Integer::I16,
        V1Integer::I32 => Integer::I32,
        V1Integer::I64 => Integer::I64,
    }
}

fn convert_byte_order(value: V1ByteOrder) -> ByteOrder {
    match value {
        V1ByteOrder::LE => ByteOrder::LE,
        V1ByteOrder::BE => ByteOrder::BE,
    }
}

fn convert_access(value: V1Access) -> Access {
    match value {
        V1Access::RW => Access::RW,
        V1Access::RO => Access::RO,
        V1Access::WO => Access::WO,
    }
}

fn convert_boundary(value: &Boundary) -> &'static str {
    match value {
        dd_v1_convert_case::Boundary::Hyphen => "-",
        dd_v1_convert_case::Boundary::Underscore => "_",
        dd_v1_convert_case::Boundary::Space => " ",
        dd_v1_convert_case::Boundary::UpperLower => "Aa",
        dd_v1_convert_case::Boundary::LowerUpper => "bB",
        dd_v1_convert_case::Boundary::DigitUpper => "1A",
        dd_v1_convert_case::Boundary::UpperDigit => "A1",
        dd_v1_convert_case::Boundary::DigitLower => "1a",
        dd_v1_convert_case::Boundary::LowerDigit => "a1",
        dd_v1_convert_case::Boundary::Acronym => "AAa",
    }
}

fn convert_object(
    object: &Object,
    all_objects: &[Object],
    arena: &mut AstArena,
) -> Result<NodeId, DynError> {
    let node = match object {
        Object::Block(block) => convert_block(block, all_objects, arena)?,
        Object::Register(register) => convert_register(register, None, arena)?,
        Object::Command(command) => convert_command(command, None, None, arena)?,
        Object::Buffer(buffer) => convert_buffer(buffer, arena)?,
        Object::Ref(ref_object) => convert_ref_object(ref_object, all_objects, arena)?,
    };

    Ok(node)
}

fn convert_ref_object(
    ref_object: &RefObject,
    all_objects: &[Object],
    arena: &mut AstArena,
) -> Result<NodeId, DynError> {
    match &ref_object.object_override {
        ObjectOverride::Block(block_override) => {
            let Some(Object::Block(original_block)) = all_objects
                .iter()
                .find(|o| object_name(o) == block_override.name)
            else {
                return Err(DynError::new("could not find the original block"));
            };

            let overridden_block = Block {
                cfg_attr: original_block.cfg_attr.clone(),
                description: ref_object.description.clone(),
                name: ref_object.name.clone(),
                address_offset: block_override
                    .address_offset
                    .unwrap_or(original_block.address_offset),
                repeat: block_override.repeat.or(original_block.repeat),
                objects: original_block.objects.clone(),
            };

            convert_block(&overridden_block, all_objects, arena)
        }
        ObjectOverride::Register(register_override) => {
            let Some(Object::Register(original_register)) = all_objects
                .iter()
                .find(|o| object_name(o) == register_override.name)
            else {
                return Err(DynError::new("could not find the original register"));
            };

            let overridden_register = Register {
                cfg_attr: original_register.cfg_attr.clone(),
                description: ref_object.description.clone(),
                name: ref_object.name.clone(),
                access: register_override.access.unwrap_or(original_register.access),
                byte_order: Default::default(),
                bit_order: Default::default(),
                allow_bit_overlap: Default::default(),
                allow_address_overlap: register_override.allow_address_overlap,
                address: register_override
                    .address
                    .unwrap_or(original_register.address),
                size_bits: Default::default(),
                reset_value: register_override
                    .reset_value
                    .clone()
                    .or(original_register.reset_value.clone()),
                repeat: register_override.repeat.or(original_register.repeat),
                fields: Default::default(),
            };

            convert_register(
                &overridden_register,
                Some(register_override.name.clone()),
                arena,
            )
        }
        ObjectOverride::Command(command_override) => {
            let Some(Object::Command(original_command)) = all_objects
                .iter()
                .find(|o| object_name(o) == command_override.name)
            else {
                return Err(DynError::new("could not find the original command"));
            };

            let overridden_command = Command {
                cfg_attr: original_command.cfg_attr.clone(),
                description: ref_object.description.clone(),
                name: ref_object.name.clone(),
                byte_order: Default::default(),
                bit_order: Default::default(),
                allow_bit_overlap: Default::default(),
                allow_address_overlap: command_override.allow_address_overlap,
                address: command_override.address.unwrap_or(original_command.address),
                size_bits_in: Default::default(),
                size_bits_out: Default::default(),
                repeat: command_override.repeat.or(original_command.repeat),
                in_fields: Default::default(),
                out_fields: Default::default(),
            };

            convert_command(
                &overridden_command,
                (!original_command.in_fields.is_empty())
                    .then(|| format!("{}FieldsIn", original_command.name)),
                (!original_command.out_fields.is_empty())
                    .then(|| format!("{}FieldsOut", original_command.name)),
                arena,
            )
        }
    }
}

fn convert_register(
    register: &Register,
    fieldset_override: Option<String>,
    arena: &mut AstArena,
) -> Result<NodeId, DynError> {
    let node = Node {
        doc_comments: register
            .description
            .lines()
            .map(|l| l.intern().with_dummy_span())
            .collect(),
        node_type: Ident::new_no_span("register".intern()),
        name: Ident::new_no_span(register.name.intern()),
        repeat: register
            .repeat
            .map(convert_repeat)
            .transpose()?
            .map(SpanExt::with_dummy_span),
        type_specifier: None,
        short_properties: Vec::new(),
        properties: [
            Some(
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("address".intern()),
                    expression: Expression::Number(register.address.into()).with_dummy_span(),
                }
                .with_dummy_span(),
            ),
            register.allow_address_overlap.then(|| {
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("address-overlap".intern()),
                    expression: Expression::Allow.with_dummy_span(),
                }
                .with_dummy_span()
            }),
            register.reset_value.as_ref().map(|reset_value| {
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("reset".intern()),
                    expression: match reset_value {
                        device_driver_generation::mir::ResetValue::Integer(num) => {
                            Expression::Number(*num as i128)
                        }
                        device_driver_generation::mir::ResetValue::Array(items) => {
                            Expression::ByteArray(items.clone())
                        }
                    }
                    .with_dummy_span(),
                }
                .with_dummy_span()
            }),
            (!matches!(register.access, V1Access::RW)).then(|| {
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("access".intern()),
                    expression: Expression::Access(convert_access(register.access))
                        .with_dummy_span(),
                }
                .with_dummy_span()
            }),
            Some(
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("fields".intern()),
                    expression: if let Some(fieldset_override) = fieldset_override {
                        Expression::TypeReference(Ident::new_no_span(fieldset_override.intern()))
                    } else {
                        Expression::SubNode(
                            convert_fieldset(
                                None,
                                register.byte_order,
                                register.bit_order,
                                register.allow_bit_overlap,
                                register.size_bits,
                                &register.fields,
                                arena,
                            )
                            .with_message(|| "converting fieldset")?,
                        )
                    }
                    .with_dummy_span(),
                }
                .with_dummy_span(),
            ),
        ]
        .into_iter()
        .flatten()
        .collect(),
        sub_nodes: Vec::new(),
        body_span: None,
        span: Span::dummy(),
    };
    Ok(arena.alloc_node(node))
}

fn convert_command(
    command: &Command,
    fieldset_in_override: Option<String>,
    fieldset_out_override: Option<String>,
    arena: &mut AstArena,
) -> Result<NodeId, DynError> {
    let node = Node {
        doc_comments: command
            .description
            .lines()
            .map(|l| l.intern().with_dummy_span())
            .collect(),
        node_type: Ident::new_no_span("command".intern()),
        name: Ident::new_no_span(command.name.clone().intern()),
        repeat: command
            .repeat
            .map(convert_repeat)
            .transpose()?
            .map(SpanExt::with_dummy_span),
        type_specifier: None,
        short_properties: Vec::new(),
        properties: [
            Some(
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("address".intern()),
                    expression: Expression::Number(command.address.into()).with_dummy_span(),
                }
                .with_dummy_span(),
            ),
            command.allow_address_overlap.then(|| {
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("address-overlap".intern()),
                    expression: Expression::Allow.with_dummy_span(),
                }
                .with_dummy_span()
            }),
            (!command.in_fields.is_empty() || fieldset_in_override.is_some())
                .then(|| {
                    Ok(Property {
                        doc_comments: Vec::new(),
                        name: Ident::new_no_span("fields-in".intern()),
                        expression: if let Some(fieldset_in_override) = fieldset_in_override {
                            Expression::TypeReference(Ident::new_no_span(
                                fieldset_in_override.intern(),
                            ))
                        } else {
                            Expression::SubNode(
                                convert_fieldset(
                                    Some(format!("{}FieldsIn", command.name)),
                                    command.byte_order,
                                    command.bit_order,
                                    command.allow_bit_overlap,
                                    command.size_bits_in,
                                    &command.in_fields,
                                    arena,
                                )
                                .with_message(|| "converting in fieldset")?,
                            )
                        }
                        .with_dummy_span(),
                    }
                    .with_dummy_span())
                })
                .transpose()?,
            (!command.out_fields.is_empty() || fieldset_out_override.is_some())
                .then(|| {
                    Ok(Property {
                        doc_comments: Vec::new(),
                        name: Ident::new_no_span("fields-out".intern()),
                        expression: if let Some(fieldset_out_override) = fieldset_out_override {
                            Expression::TypeReference(Ident::new_no_span(
                                fieldset_out_override.intern(),
                            ))
                        } else {
                            Expression::SubNode(
                                convert_fieldset(
                                    Some(format!("{}FieldsOut", command.name)),
                                    command.byte_order,
                                    command.bit_order,
                                    command.allow_bit_overlap,
                                    command.size_bits_out,
                                    &command.out_fields,
                                    arena,
                                )
                                .with_message(|| "converting out fieldset")?,
                            )
                        }
                        .with_dummy_span(),
                    }
                    .with_dummy_span())
                })
                .transpose()?,
        ]
        .into_iter()
        .flatten()
        .collect(),
        sub_nodes: Vec::new(),
        body_span: None,
        span: Span::dummy(),
    };
    Ok(arena.alloc_node(node))
}

fn convert_fieldset(
    name: Option<String>,
    byte_order: Option<V1ByteOrder>,
    bit_order: BitOrder,
    allow_bit_overlap: bool,
    size_bits: u32,
    fields: &[Field],
    arena: &mut AstArena,
) -> Result<NodeId, DynError> {
    if !size_bits.is_multiple_of(8) {
        return Err(DynError::new(
            "size-bits is not a multiple of 8. This is no longer supported in v2",
        ));
    }
    if matches!(bit_order, BitOrder::MSB0) {
        return Err(DynError::new(
            "bitorder is MSB0. This is no longer supported in v2 which only supports LSB0",
        ));
    }

    let node = Node {
        doc_comments: Vec::new(),
        node_type: Ident::new_no_span("fieldset".intern()),
        name: Ident::new_no_span(name.as_deref().unwrap_or("_").intern()),
        repeat: None,
        type_specifier: None,
        short_properties: Vec::new(),
        properties: [
            Some(
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("size-bytes".intern()),
                    expression: Expression::Number((size_bits / 8).into()).with_dummy_span(),
                }
                .with_dummy_span(),
            ),
            byte_order.map(|byte_order| {
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("byte-order".intern()),
                    expression: Expression::ByteOrder(convert_byte_order(byte_order))
                        .with_dummy_span(),
                }
                .with_dummy_span()
            }),
            allow_bit_overlap.then(|| {
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("bit-overlap".intern()),
                    expression: Expression::Allow.with_dummy_span(),
                }
                .with_dummy_span()
            }),
        ]
        .into_iter()
        .flatten()
        .collect(),
        sub_nodes: fields
            .iter()
            .map(|f| {
                convert_field(f, arena).with_message(|| format!("converting field {}", f.name))
            })
            .collect::<Result<Vec<_>, _>>()?,
        body_span: None,
        span: Span::dummy(),
    };
    Ok(arena.alloc_node(node))
}

fn convert_field(field: &Field, arena: &mut AstArena) -> Result<NodeId, DynError> {
    let field_len = field.field_address.len();
    let use_auto_base_type = (field.base_type == V1BaseType::Bool && field_len == 1)
        || (field.base_type == V1BaseType::Uint && field_len >= 1);
    let use_type_specifier = !use_auto_base_type || field.field_conversion.is_some();

    let node = Node {
        doc_comments: field
            .description
            .lines()
            .map(|l| l.intern().with_dummy_span())
            .collect(),
        node_type: Ident::new_no_span("field".intern()),
        name: Ident::new_no_span(field.name.clone().intern()),
        repeat: None,
        type_specifier: use_type_specifier.then(|| {
            TypeSpecifier {
                base_type: if use_auto_base_type {
                    BaseType::Unspecified
                } else {
                    convert_base_type(field.base_type)
                }
                .with_dummy_span(),
                use_try: field
                    .field_conversion
                    .as_ref()
                    .is_some_and(|fc| fc.use_try()),
                conversion: field
                    .field_conversion
                    .as_ref()
                    .map(|fc| convert_field_conversion(fc, arena)),
            }
            .with_dummy_span()
        }),
        short_properties: [
            Some(
                if field_len == 1 {
                    Expression::Number(field.field_address.start.into())
                } else {
                    Expression::AddressRange {
                        end: (field.field_address.end - 1).into(),
                        start: field.field_address.start.into(),
                    }
                }
                .with_dummy_span(),
            ),
            (!matches!(field.access, V1Access::RW))
                .then(|| Expression::Access(convert_access(field.access)).with_dummy_span()),
        ]
        .into_iter()
        .flatten()
        .collect(),
        properties: Vec::new(),
        sub_nodes: Vec::new(),
        body_span: None,
        span: Span::dummy(),
    };
    Ok(arena.alloc_node(node))
}

fn convert_buffer(buffer: &Buffer, arena: &mut AstArena) -> Result<NodeId, DynError> {
    Ok(arena.alloc_node(Node {
        doc_comments: buffer
            .description
            .lines()
            .map(|l| l.intern().with_dummy_span())
            .collect(),
        node_type: Ident::new_no_span("buffer".intern()),
        name: Ident::new_no_span(buffer.name.clone().intern()),
        repeat: None,
        type_specifier: None,
        short_properties: Vec::new(),
        properties: [
            (!matches!(buffer.access, V1Access::RW)).then(|| {
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("access".intern()),
                    expression: Expression::Access(convert_access(buffer.access)).with_dummy_span(),
                }
                .with_dummy_span()
            }),
            Some(
                Property {
                    doc_comments: Vec::new(),
                    name: Ident::new_no_span("address".intern()),
                    expression: Expression::Number(buffer.address.into()).with_dummy_span(),
                }
                .with_dummy_span(),
            ),
        ]
        .into_iter()
        .flatten()
        .collect(),
        sub_nodes: Vec::new(),
        body_span: None,
        span: Span::dummy(),
    }))
}

fn convert_block(
    block: &Block,
    all_objects: &[Object],
    arena: &mut AstArena,
) -> Result<NodeId, DynError> {
    let node = Node {
        doc_comments: block
            .description
            .lines()
            .map(|l| l.intern().with_dummy_span())
            .collect(),
        node_type: Ident::new_no_span("block".intern()),
        name: Ident::new_no_span(block.name.intern()),
        repeat: block
            .repeat
            .map(convert_repeat)
            .transpose()?
            .map(SpanExt::with_dummy_span),
        type_specifier: None,
        short_properties: Vec::new(),
        properties: vec![
            Property {
                doc_comments: Vec::new(),
                name: Ident::new_no_span("address-offset".intern()),
                expression: Expression::Number(block.address_offset.into()).with_dummy_span(),
            }
            .with_dummy_span(),
        ],
        sub_nodes: block
            .objects
            .iter()
            .map(|o| {
                convert_object(o, all_objects, arena)
                    .with_message(|| format!("converting object {}", object_name(o)))
            })
            .collect::<Result<Vec<_>, _>>()?,
        body_span: None,
        span: Span::dummy(),
    };
    Ok(arena.alloc_node(node))
}

fn convert_repeat(repeat: V1Repeat) -> Result<Repeat, DynError> {
    Ok(Repeat {
        source: RepeatSource::Count(
            NonZeroU32::new(
                u32::try_from(repeat.count).with_message(|| "converting repeat count")?,
            )
            .ok_or_else(|| DynError::new("converting repeat count"))?,
        )
        .with_dummy_span(),
        stride: Stride::Explicit {
            value: (repeat.stride as i128).with_dummy_span(),
            keyword: Span::dummy(),
        },
    })
}

fn object_name(object: &Object) -> &str {
    match object {
        Object::Block(block) => &block.name,
        Object::Register(register) => &register.name,
        Object::Command(command) => &command.name,
        Object::Buffer(buffer) => &buffer.name,
        Object::Ref(ref_object) => &ref_object.name,
    }
}

fn convert_base_type(value: V1BaseType) -> BaseType {
    match value {
        V1BaseType::Unspecified => BaseType::Unspecified,
        V1BaseType::Bool => BaseType::Bool,
        V1BaseType::Uint => BaseType::Uint,
        V1BaseType::Int => BaseType::Int,
        V1BaseType::FixedSize(integer) => BaseType::FixedSize(convert_integer(integer)),
    }
}

fn convert_field_conversion(fs: &FieldConversion, arena: &mut AstArena) -> TypeConversion {
    match fs {
        FieldConversion::Direct { type_name, .. } => {
            TypeConversion::Reference(Ident::new_no_span(type_name.intern()))
        }
        FieldConversion::Enum { enum_value, .. } => {
            TypeConversion::Subnode(convert_enum(enum_value, arena))
        }
    }
}

fn convert_enum(enum_value: &Enum, arena: &mut AstArena) -> NodeId {
    arena.alloc_node(Node {
        doc_comments: enum_value
            .description
            .lines()
            .map(|l| l.intern().with_dummy_span())
            .collect(),
        node_type: Ident::new_no_span("enum".intern()),
        name: Ident::new_no_span(enum_value.name.intern()),
        repeat: None,
        type_specifier: None,
        short_properties: Vec::new(),
        properties: enum_value
            .variants
            .iter()
            .map(|variant| {
                Property {
                    doc_comments: variant
                        .description
                        .lines()
                        .map(|l| l.intern().with_dummy_span())
                        .collect(),
                    name: Ident::new_no_span(variant.name.intern()),
                    expression: match variant.value {
                        device_driver_generation::mir::EnumValue::Unspecified => Expression::Auto,
                        device_driver_generation::mir::EnumValue::Specified(num) => {
                            Expression::Number(num)
                        }
                        device_driver_generation::mir::EnumValue::Default => {
                            Expression::DefaultNumber(None)
                        }
                        device_driver_generation::mir::EnumValue::CatchAll => {
                            Expression::CatchAllNumber(None)
                        }
                    }
                    .with_dummy_span(),
                }
                .with_dummy_span()
            })
            .collect(),
        sub_nodes: Vec::new(),
        body_span: None,
        span: Span::dummy(),
    })
}
