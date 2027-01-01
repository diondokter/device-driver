use std::path::Path;

use chumsky::Parser;
use device_driver_diagnostics::{DynError, ResultExt};

use crate::{InputType, RichExtra};

pub fn gen_docs(output_path: &Path) -> Result<(), DynError> {
    // railroad

    gen_railroad(&output_path.join("node.svg"), super::node())
        .context("generating node railroad diagram")?;
    gen_railroad(&output_path.join("range.svg"), super::range())
        .context("generating range railroad diagram")?;
    gen_railroad(&output_path.join("byte-array.svg"), super::byte_array())
        .context("generating byte-array railroad diagram")?;
    gen_railroad(
        &output_path.join("simple-expression.svg"),
        super::simple_expression(),
    )
    .context("generating nodsimple-expressione railroad diagram")?;
    gen_railroad(&output_path.join("repeat.svg"), super::repeat())
        .context("generating repeat railroad diagram")?;
    gen_railroad(
        &output_path.join("property.svg"),
        super::property(super::node()),
    )
    .context("generating property railroad diagram")?;
    gen_railroad(
        &output_path.join("type-specifier.svg"),
        super::type_specifier(super::node()),
    )
    .context("generating type-specifier railroad diagram")?;
    gen_railroad(
        &output_path.join("node-body.svg"),
        super::node_body(super::node()),
    )
    .context("generating node-body railroad diagram")?;

    // ebnf

    gen_ebnf(&output_path.join("node.ebnf"), super::node())
        .context("generating node railroad diagram")?;
    gen_ebnf(&output_path.join("range.ebnf"), super::range())
        .context("generating range railroad diagram")?;
    gen_ebnf(&output_path.join("byte-array.ebnf"), super::byte_array())
        .context("generating byte-array railroad diagram")?;
    gen_ebnf(
        &output_path.join("simple-expression.ebnf"),
        super::simple_expression(),
    )
    .context("generating simple-expression railroad diagram")?;
    gen_ebnf(&output_path.join("repeat.ebnf"), super::repeat())
        .context("generating repeat railroad diagram")?;
    gen_ebnf(
        &output_path.join("property.ebnf"),
        super::property(super::node()),
    )
    .context("generating property railroad diagram")?;
    gen_ebnf(
        &output_path.join("type-specifier.ebnf"),
        super::type_specifier(super::node()),
    )
    .context("generating type-specifier railroad diagram")?;
    gen_ebnf(
        &output_path.join("node-body.ebnf"),
        super::node_body(super::node()),
    )
    .context("generating node-body railroad diagram")?;

    Ok(())
}

fn gen_railroad<'src: 'tokens, 'tokens, O>(
    output_path: &Path,
    parser: impl Parser<'tokens, InputType<'tokens, 'src>, O, RichExtra<'tokens, 'src>>,
) -> Result<(), DynError> {
    std::fs::write(output_path, parser.debug().to_railroad_svg().to_string())
        .with_context(|| format!("writing diagram to {}", output_path.display()))?;

    Ok(())
}

fn gen_ebnf<'src: 'tokens, 'tokens, O>(
    output_path: &Path,
    parser: impl Parser<'tokens, InputType<'tokens, 'src>, O, RichExtra<'tokens, 'src>>,
) -> Result<(), DynError> {
    std::fs::write(output_path, parser.debug().to_ebnf())
        .with_context(|| format!("writing diagram to {}", output_path.display()))?;

    Ok(())
}
