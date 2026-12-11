use std::{any::type_name, collections::HashSet, error::Error, fmt::Display};

use crate::{
    MirOptions, PassTiming,
    model::{Manifest, ObjectId},
    passes::{
        access_set::AccessSet, address_properties_used::AddressPropertiesUsed,
        address_types_big_enough::AddressTypesBigEnough,
        address_types_specified::AddressTypesSpecified,
        addresses_non_overlapping::AddressesNonOverlapping,
        base_types_specified::BaseTypesSpecified, bit_ranges_validated::BitRangesValidated,
        bool_fields_checked::BoolFieldsChecked, byte_order_specified::ByteOrderSpecified,
        device_configs_valid::DeviceConfigsValid, device_name_is_pascal::DeviceNameIsPascal,
        enum_values_checked::EnumValuesChecked, extern_values_checked::ExternValuesChecked,
        field_conversion_valid::FieldConversionValid, field_set_refs_valid::FieldsetRefsValid,
        local_namespaces_assigned::LocalNamespacesAssigned, names_checked::NamesChecked,
        names_unique::NamesUnique, repeat_math_checked::RepeatMathChecked,
        repeat_stride_validated::RepeatStrideValidated,
        reserved_names_checked::ReservedNamesChecked, reset_values_converted::ResetValuesConverted,
    },
};
use device_driver_common::instant::Instant;
use device_driver_diagnostics::{Diagnostics, DynError, ResultExt};

mod access_set;
mod address_properties_used;
mod address_types_big_enough;
mod address_types_specified;
mod addresses_non_overlapping;
mod base_types_specified;
mod bit_ranges_validated;
mod bool_fields_checked;
mod byte_order_specified;
mod device_configs_valid;
mod device_name_is_pascal;
mod enum_values_checked;
mod extern_values_checked;
mod field_conversion_valid;
mod field_set_refs_valid;
mod local_namespaces_assigned;
mod names_checked;
mod names_unique;
mod repeat_math_checked;
mod repeat_stride_validated;
mod reserved_names_checked;
mod reset_values_converted;

// TODO: Make const when possible in a future Rust version
fn get_default_passes() -> [PassInfo; 22] {
    [
        PassInfo::get::<LocalNamespacesAssigned>(),
        PassInfo::get::<DeviceConfigsValid>(),
        PassInfo::get::<AddressPropertiesUsed>(),
        PassInfo::get::<EnumValuesChecked>(),
        PassInfo::get::<ExternValuesChecked>(),
        PassInfo::get::<BaseTypesSpecified>(),
        PassInfo::get::<DeviceNameIsPascal>(),
        PassInfo::get::<NamesChecked>(),
        PassInfo::get::<AccessSet>(),
        PassInfo::get::<NamesUnique>(),
        PassInfo::get::<FieldsetRefsValid>(),
        PassInfo::get::<RepeatStrideValidated>(),
        PassInfo::get::<RepeatMathChecked>(),
        PassInfo::get::<FieldConversionValid>(),
        PassInfo::get::<ByteOrderSpecified>(),
        PassInfo::get::<ResetValuesConverted>(),
        PassInfo::get::<BoolFieldsChecked>(),
        PassInfo::get::<BitRangesValidated>(),
        PassInfo::get::<AddressTypesSpecified>(),
        PassInfo::get::<AddressTypesBigEnough>(),
        PassInfo::get::<AddressesNonOverlapping>(),
        PassInfo::get::<ReservedNamesChecked>(),
    ]
}

pub fn run_passes(
    manifest: &mut Manifest,
    options: &MirOptions,
    diagnostics: &mut Diagnostics,
) -> Result<Vec<PassTiming>, DynError> {
    let passes = get_default_passes();

    let passes = if options.randomize_mir_passes {
        randomize_passes(&passes, options.randomize_mir_passes_seed)
    } else {
        passes.to_vec()
    };

    if options.check_assumptions {
        check_assumptions(&passes, true).with_message(|| "checking mir pass assumptions")?;
    }

    let mut timings = Vec::with_capacity(passes.len());

    // Run the passes
    for pass in passes {
        let start = Instant::now();

        (pass.pass)(manifest, diagnostics)?;

        timings.push(PassTiming {
            name: pass.name.into(),
            duration: start.elapsed(),
        });
    }

    Ok(timings)
}

trait Pass {
    const ASSUMPTIONS_MADE: &[Assumption];
    const ASSUMPTIONS_RELEASED: &[Assumption];

    fn run_pass(
        manifest: &mut Manifest,
        diagnostics: &mut Diagnostics,
    ) -> Result<HashSet<ObjectId>, DynError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Assumption {
    DeviceConfigsValid,
    FieldsetRefsValid,
    FieldBaseTypesSpecified,
    ExternBaseTypesSpecified,
    EnumBaseTypesSpecified,
    AddressTypesSpecified,
    /// Repeat stride is set to explicit and is nonzero
    RepeatStrideValid,
    ByteOrderSpecified,
    RepeatEnumRefValid,
    NamesUnique,
    NamesValid,
    EnumsNotEmpty,
    RepeatMathChecked,
    AccessSet,
    LocalNamespacesAssigned,

    _End, // Keep as the last element
}

impl Assumption {
    const ALL_ASSUMPTIONS: &[Assumption] = &[
        Assumption::DeviceConfigsValid,
        Assumption::FieldsetRefsValid,
        Assumption::FieldBaseTypesSpecified,
        Assumption::ExternBaseTypesSpecified,
        Assumption::EnumBaseTypesSpecified,
        Assumption::AddressTypesSpecified,
        Assumption::RepeatStrideValid,
        Assumption::ByteOrderSpecified,
        Assumption::RepeatEnumRefValid,
        Assumption::NamesUnique,
        Assumption::NamesValid,
        Assumption::EnumsNotEmpty,
        Assumption::RepeatMathChecked,
        Assumption::AccessSet,
        Assumption::LocalNamespacesAssigned,
    ];

    const _ALL_ASSUMPTIONS_PRESENT_CHECK: () =
        const { assert!(Self::ALL_ASSUMPTIONS.len() == Self::_End as usize) };
}

#[derive(Debug, Clone)]
struct PassInfo {
    assumptions_made: &'static [Assumption],
    assumptions_released: &'static [Assumption],
    pass: fn(manifest: &mut Manifest, diagnostics: &mut Diagnostics) -> Result<(), DynError>,
    name: &'static str,
}

impl PassInfo {
    fn get<P: Pass>() -> Self {
        Self {
            assumptions_made: P::ASSUMPTIONS_MADE,
            assumptions_released: P::ASSUMPTIONS_RELEASED,
            pass: Self::run_pass::<P>,
            name: type_name::<P>(),
        }
    }

    fn run_pass<P: Pass>(
        manifest: &mut Manifest,
        diagnostics: &mut Diagnostics,
    ) -> Result<(), DynError> {
        let removals = P::run_pass(manifest, diagnostics)
            .with_message(|| format!("could not finish {} MIR pass", type_name::<P>()))?;
        for removal in removals {
            manifest.remove_object(removal);
        }
        Ok(())
    }
}

/// Checks if the assumptions hold for the given pass infos (and their order).
/// If not, then Err is returned info about the pass that failed.
fn check_assumptions(passes: &[PassInfo], check_all_released: bool) -> Result<(), FailedPass> {
    let mut released_assumptions = HashSet::new();

    for pass in passes {
        // Check if all assumptions made are released
        for made_assumption in pass.assumptions_made {
            if !released_assumptions.contains(made_assumption) {
                return Err(FailedPass {
                    pass_name: pass.name,
                    unheld_assumption: *made_assumption,
                });
            }
        }

        // This pass held, release the assumptions for later passes
        for released_assumption in pass.assumptions_released {
            released_assumptions.insert(*released_assumption);
        }
    }

    if check_all_released {
        // Check all possible assumptions have been released
        for assumption in Assumption::ALL_ASSUMPTIONS {
            assert!(
                released_assumptions.contains(assumption),
                "{assumption:?} hasn't been released"
            );
        }
    }

    Ok(())
}

fn randomize_passes(passes: &[PassInfo], seed: Option<u64>) -> Vec<PassInfo> {
    let mut rng = if let Some(seed) = seed {
        fastrand::Rng::with_seed(seed)
    } else {
        fastrand::Rng::new()
    };

    let mut randomized_passes = Vec::new();
    let mut unused_passes = passes.to_vec();
    let mut released_assumptions = HashSet::new();

    while !unused_passes.is_empty() {
        let valid_passes = unused_passes
            .iter()
            .filter(|pass| {
                pass.assumptions_made
                    .iter()
                    .all(|made_assumption| released_assumptions.contains(made_assumption))
            })
            .collect::<Vec<_>>();

        if valid_passes.is_empty() {
            panic!("no valid passes left");
        }

        let chosen_pass = valid_passes[rng.usize(0..valid_passes.len())];
        let chosen_pass_index = unused_passes.element_offset(chosen_pass).unwrap();
        let chosen_pass = unused_passes.remove(chosen_pass_index);

        for released_assumption in chosen_pass.assumptions_released {
            released_assumptions.insert(*released_assumption);
        }

        randomized_passes.push(chosen_pass);
    }

    randomized_passes
}

#[derive(Debug)]
struct FailedPass {
    pass_name: &'static str,
    unheld_assumption: Assumption,
}

impl Display for FailedPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "pass `{}` makes assumption `{:?}`, but that assumption hasn't been released yet",
            self.pass_name, self.unheld_assumption
        )
    }
}
impl Error for FailedPass {}

#[cfg(test)]
mod tests {
    use super::*;

    struct IndependentPass;
    impl Pass for IndependentPass {
        const ASSUMPTIONS_MADE: &[Assumption] = &[];
        const ASSUMPTIONS_RELEASED: &[Assumption] = &[Assumption::AddressTypesSpecified];

        fn run_pass(
            _manifest: &mut Manifest,
            _diagnostics: &mut Diagnostics,
        ) -> Result<HashSet<ObjectId>, DynError> {
            todo!()
        }
    }

    struct DependentPass;
    impl Pass for DependentPass {
        const ASSUMPTIONS_MADE: &[Assumption] = &[Assumption::AddressTypesSpecified];
        const ASSUMPTIONS_RELEASED: &[Assumption] = &[];

        fn run_pass(
            _manifest: &mut Manifest,
            _diagnostics: &mut Diagnostics,
        ) -> Result<HashSet<ObjectId>, DynError> {
            todo!()
        }
    }

    #[test]
    fn check_assumptions_correct() {
        check_assumptions(
            &[
                PassInfo::get::<IndependentPass>(),
                PassInfo::get::<DependentPass>(),
            ],
            false,
        )
        .unwrap();
        check_assumptions(
            &[
                PassInfo::get::<DependentPass>(),
                PassInfo::get::<IndependentPass>(),
            ],
            false,
        )
        .unwrap_err();
    }

    #[test]
    fn randomize_ok() {
        for i in 0..100 {
            let passes = randomize_passes(&get_default_passes(), Some(i));
            check_assumptions(&passes, true).unwrap();
        }
    }
}
