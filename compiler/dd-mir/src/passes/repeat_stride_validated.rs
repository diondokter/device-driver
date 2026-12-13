use std::collections::{HashMap, HashSet};

use crate::{
    model::{FieldId, Manifest, ObjectId, ObjectType, RegisterId},
    passes::{Assumption, Pass},
};
use device_driver_common::{
    span::{Span, SpanExt},
    specifiers::{AddressMode, Stride},
};
use device_driver_diagnostics::{
    Diagnostics, DynError,
    errors::{AutoStrideNotPossible, ZeroStrideRepeat},
};

pub struct RepeatStrideValidated;

impl Pass for RepeatStrideValidated {
    const ASSUMPTIONS_MADE: &[Assumption] = &[Assumption::FieldsetRefsValid];
    const ASSUMPTIONS_RELEASED: &[Assumption] = &[Assumption::RepeatStrideValid];

    fn run_pass(
        manifest: &mut Manifest,
        diagnostics: &mut Diagnostics,
    ) -> Result<HashSet<ObjectId>, DynError> {
        let mut removals = HashSet::new();
        let mut new_strides = HashMap::new();

        for (object_id, object) in manifest.objects_enumerated() {
            let Some(repeat) = object.repeat() else {
                continue;
            };

            let stride_span = match repeat.stride {
                Stride::Explicit { value, .. } => {
                    if value == 0 {
                        diagnostics.add(ZeroStrideRepeat { stride: value.span });
                        removals.insert(object_id);
                    }
                    continue;
                }
                Stride::Auto { underscore, .. } => underscore,
                Stride::Unspecified { .. } => repeat.span,
            };

            // Collect the new strides
            if let Some(new_stride) = calculate_auto_stride(manifest, object_id)? {
                if new_stride == 0 {
                    diagnostics.add(ZeroStrideRepeat {
                        stride: stride_span,
                    });
                    removals.insert(object_id);
                    continue;
                }

                new_strides.insert(object_id, new_stride.with_span(stride_span));
            } else {
                diagnostics.add(AutoStrideNotPossible {
                    stride: stride_span,
                    insertion: repeat.stride.insertion_span(),
                });
                removals.insert(object_id);
            }
        }

        // Set the new strides
        for (object_id, value) in new_strides {
            object_id
                .get_mut(manifest)
                .unwrap()
                .repeat_mut()
                .unwrap()
                .stride = Stride::Explicit {
                value,
                keyword: Span::dummy(),
            }
        }

        Ok(removals)
    }
}

fn calculate_auto_stride(
    manifest: &Manifest,
    object_id: ObjectId,
) -> Result<Option<i128>, DynError> {
    match object_id.object_type() {
        ObjectType::Block => Ok(None),
        ObjectType::Register => {
            let register = RegisterId::try_from(object_id)
                .unwrap()
                .get(manifest)
                .ok_or_else(|| DynError::new("could not find register"))?;

            let Some(address_mode) = manifest.object_config(object_id).register_address_mode else {
                return Ok(None);
            };

            match address_mode.value {
                AddressMode::Mapped => {
                    let fs = manifest
                        .find_fieldset_by_ref(&register.field_set_ref)
                        .unwrap();
                    Ok(Some(fs.size_bytes.value as i128))
                }
                AddressMode::Indexed => Ok(Some(1)),
            }
        }
        ObjectType::Command => Ok(Some(1)),
        ObjectType::Buffer => Ok(Some(1)),
        ObjectType::Field => Ok(Some(
            FieldId::try_from(object_id)
                .unwrap()
                .get(manifest)
                .ok_or_else(|| DynError::new("could not find field"))?
                .field_address
                .len() as i128,
        )),
        ty => Err(DynError::new(format!(
            "can't calculate auto stride for {ty:?} types since they don't have repeats"
        ))),
    }
}
