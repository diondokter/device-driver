use std::{
    collections::{HashSet, VecDeque},
    num::NonZero,
};

use device_driver_common::{
    span::{Span, SpanExt, Spanned},
    specifiers::{AddressMode, Repeat, RepeatSource, Stride},
};

use crate::{
    model::{Device, Manifest, Object, ObjectId},
    passes::{Assumption, Pass},
};
use device_driver_diagnostics::{Diagnostics, DynError, ResultExt, errors::AddressOverlap};

/// Checks if object addresses aren't overlapping when not allowed
pub struct AddressesNonOverlapping;

impl Pass for AddressesNonOverlapping {
    const ASSUMPTIONS_MADE: &[Assumption] = &[
        Assumption::RepeatStrideValid,
        Assumption::RepeatEnumRefValid,
        Assumption::NamesUnique,
        Assumption::FieldsetRefsValid,
    ];
    const ASSUMPTIONS_RELEASED: &[Assumption] = &[];

    fn run_pass(
        manifest: &mut Manifest,
        diagnostics: &mut Diagnostics,
    ) -> Result<HashSet<ObjectId>, DynError> {
        for device in manifest.devices.iter() {
            let register_addresses = find_object_addresses(manifest, device, |o| {
                matches!(o, Object::Block(_) | Object::Register(_))
            })
            .with_message(|| "finding register object addresses")?;
            check_for_overlap(&register_addresses, diagnostics);
            let command_addresses = find_object_addresses(manifest, device, |o| {
                matches!(o, Object::Block(_) | Object::Command(_))
            })
            .with_message(|| "finding command object addresses")?;
            check_for_overlap(&command_addresses, diagnostics);
            let buffer_addresses = find_object_addresses(manifest, device, |o| {
                matches!(o, Object::Block(_) | Object::Buffer(_))
            })
            .with_message(|| "finding buffer object addresses")?;
            check_for_overlap(&buffer_addresses, diagnostics);
        }

        Ok(Default::default())
    }
}

fn overlap_point(x1: i128, x2: i128, y1: i128, y2: i128) -> Option<i128> {
    if (x1..x2).is_empty() || (y1..y2).is_empty() {
        None
    } else if (x1..x2).contains(&y1) {
        Some(y1)
    } else if (x1..x2).contains(&(y2 - 1)) {
        Some(y2 - 1)
    } else if (y1..y2).contains(&x1) {
        Some(x1)
    } else if (y1..y2).contains(&(x2 - 1)) {
        Some(x2 - 1)
    } else {
        None
    }
}

fn check_for_overlap(addresses: &[ObjectAddress], diagnostics: &mut Diagnostics) {
    for (i, address) in addresses.iter().enumerate() {
        for check_address in addresses.iter().skip(i + 1) {
            let address_start = address.address.value;
            let address_end = address_start + address.size.value as i128;

            let check_address_start = check_address.address.value;
            let check_address_end = check_address_start + check_address.size.value as i128;

            if let Some(overlap_point) = overlap_point(
                address_start,
                address_end,
                check_address_start,
                check_address_end,
            ) && (!address.allow_overlap || !check_address.allow_overlap)
            {
                diagnostics.add(AddressOverlap {
                    address: overlap_point,
                    object_1: address.id.span,
                    object_1_address: address.address.span,
                    object_1_size: address.size.span,
                    repeat_offset_1: address.repeat_offset,
                    object_2: check_address.id.span,
                    object_2_address: check_address.address.span,
                    object_2_size: check_address.size.span,
                    repeat_offset_2: check_address.repeat_offset,
                });
            }
        }
    }
}

struct ObjectAddress {
    id: Spanned<ObjectId>,
    // Address including repeat offset
    address: Spanned<i128>,
    size: Spanned<u32>,
    repeat_offset: Option<i128>,
    allow_overlap: bool,
}

fn find_object_addresses<'m>(
    manifest: &'m Manifest,
    device: &'m Device,
    filter: impl Fn(Object<'m>) -> bool,
) -> Result<Vec<ObjectAddress>, DynError> {
    let mut object_addresses = Vec::new();

    let mut children_left = vec![device.children.len()];
    let mut address_offsets = vec![device.address_offset.value];

    let mut children_queue = VecDeque::from(device.children.clone());

    while let Some(object_id) = children_queue.pop_front() {
        let object = manifest.object(object_id).unwrap();
        while children_left.last() == Some(&0) {
            children_left.pop();
            address_offsets.pop();
        }

        *children_left.last_mut().unwrap() -= 1;

        if !filter(object) {
            continue;
        }

        // Only non-block and non-device objects are cared about for the addresses
        if let Some(address) = object.address()
            && matches!(
                object,
                Object::Register(_) | Object::Command(_) | Object::Buffer(_)
            )
        {
            let size = if matches!(
                device.device_config.register_address_mode.map(|s| s.value),
                Some(AddressMode::Mapped)
            ) && let Object::Register(object) = object
            {
                let Some(fs) = manifest.find_fieldset_by_ref(&object.field_set_ref.value) else {
                    return Err(DynError::new(format!(
                        "returned object for `{}` is none or not a fieldset, but it was safe to assume it would be",
                        object.field_set_ref
                    )));
                };

                fs.size_bytes
            } else {
                1.with_dummy_span()
            };

            let repeat = object.repeat().cloned().unwrap_or(Repeat {
                source: RepeatSource::Count(NonZero::new(1).unwrap()).with_dummy_span(),
                stride: Stride::Explicit {
                    keyword: Span::dummy(),
                    value: 0.with_dummy_span(),
                },
                span: Span::dummy(),
            });

            let total_address_offsets = address_offsets.iter().sum::<i128>();

            // If the stride is 0, everything overlaps. We don't need infinite diagnostics about that,
            // so limit the elements we look at. Otherwise we could OOM
            let max_elements = if repeat.stride.as_explicit().unwrap().value == 0 {
                5
            } else {
                usize::MAX
            };

            match repeat.source.value {
                RepeatSource::Count(count) => {
                    for index in (0..i128::from(count.get())).take(max_elements) {
                        let repeat_offset = index * repeat.stride.as_explicit().unwrap().value;
                        let address_value = total_address_offsets + address.value + repeat_offset;

                        object_addresses.push(ObjectAddress {
                            id: object_id.with_span(object.name_span()),
                            address: address_value.with_span(address.span),
                            size,
                            repeat_offset: object.repeat().map(|_| repeat_offset),
                            allow_overlap: object.allow_address_overlap(),
                        });
                    }
                }
                RepeatSource::Enum(enum_name) => {
                    let enum_value = manifest
                        .find_object(&enum_name)
                        .expect("A mir pass checked this enum exists")
                        .as_enum()
                        .expect("A mir pass checked this is an enum");

                    for (discriminant, _) in enum_value
                        .iter_variants_with_discriminant(&manifest.enum_variants)
                        .take(max_elements)
                    {
                        let repeat_offset =
                            discriminant * repeat.stride.as_explicit().unwrap().value;
                        let address_value = total_address_offsets + address.value + repeat_offset;

                        object_addresses.push(ObjectAddress {
                            id: object_id.with_span(object.name_span()),
                            address: address_value.with_span(address.span),
                            size,
                            repeat_offset: Some(repeat_offset),
                            allow_overlap: object.allow_address_overlap(),
                        });
                    }
                }
            }
        }

        match object {
            Object::Device(d) => {
                address_offsets.push(d.address_offset.value);
                children_left.push(d.children.len());
                for sub_child in d.children.iter().rev() {
                    children_queue.push_front(*sub_child);
                }
            }
            Object::Block(b) => {
                address_offsets.push(b.address_offset.value);
                children_left.push(b.children.len());
                for sub_child in b.children.iter().rev() {
                    children_queue.push_front(*sub_child);
                }
            }
            _ => (),
        }
    }

    Ok(object_addresses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_overlap_point() {
        std::assert_matches!(overlap_point(0, 1, 1, 2), None);
        std::assert_matches!(overlap_point(0, 2, 1, 3), Some(1));
    }
}
