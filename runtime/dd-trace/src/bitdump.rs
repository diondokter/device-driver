use crate::ansi::*;
/// Bitfield visualizer, taken and adapted from https://github.com/oddlama/embedded-devices under MIT license
use core::ops::Range;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub ranges: Vec<Range<usize>>, // bit ranges
    pub name: String,
    pub base_value: String,
    pub converted_value: Option<String>,
    pub base_value_diff: Option<String>,
    pub converted_value_diff: Option<Option<String>>,
    pub reserved: bool,
}

const CELL: usize = 4; // visible width of one bit cell in the border calculations
const WITH_BORDER_WIDTH: [usize; 5] = [0, 45, 83, 121, 159];
const NO_BORDER_WIDTH: [usize; 5] = [0, 31, 53, 75, 97];

#[derive(Debug, Clone)]
struct Section {
    bit_range: Range<usize>,                 // contiguous, unsplit
    field_index: usize,                      // the corresponding field
    non_reserved_field_index: Option<usize>, // numbering for non-reserved fields
    color_index: usize,                      // color index
    label: Option<String>,                   // label to show at the *start* of this section
}

pub struct BitdumpFormatter {
    name: Option<String>,
    data: Vec<u8>,
    data_diff: Option<Vec<u8>>,
    fields: Vec<Field>,
    sections: Vec<Section>, // contiguous, UNSPLIT across lines
    borders: bool,
    row_byte_size: usize,
}

impl BitdumpFormatter {
    pub fn new(
        name: Option<String>,
        data: Vec<u8>,
        data_diff: Option<Vec<u8>>,
        mut fields: Vec<Field>,
        borders: bool,
        max_width: Option<usize>,
    ) -> Self {
        if let Some(data_diff) = &data_diff {
            debug_assert_eq!(data.len(), data_diff.len());
        }

        let mut sections = Vec::<Section>::new();
        let mut running_index = 0usize;

        fields.sort_by_key(|field| field.ranges[0].start);

        // Gather all field ranges and sort by start bit, also produce re-indexed field internal
        // bit position
        let all_ranges: Vec<(usize, &Range<usize>, Range<usize>)> = fields
            .iter()
            .enumerate()
            .flat_map(|(i, f)| {
                let mut offset = 0;
                f.ranges
                    .iter()
                    .map(move |r| {
                        let len = r.end - r.start;
                        let local = offset..offset + len;
                        offset += len;
                        (i, r, local)
                    })
                    .collect::<Vec<_>>() // we need to collect here so offset is updated properly
            })
            .collect();

        for (field_index, range, internal_range) in all_ranges {
            let field = &fields[field_index];
            let non_reserved_field_index = if field.reserved {
                None
            } else if let Some(prev) = sections.iter().find(|s| s.field_index == field_index) {
                prev.non_reserved_field_index
            } else {
                running_index += 1;
                Some(running_index)
            };

            let color_index = if let Some(nrfi) = non_reserved_field_index {
                nrfi % COLORS.len()
            } else {
                0
            };

            let label = if field.reserved {
                Some("rsv".to_string())
            } else if field.ranges.len() > 1 {
                Some(format!(
                    "{}[{}:{}]",
                    non_reserved_field_index.unwrap_or(0),
                    internal_range.end,
                    internal_range.start,
                ))
            } else {
                Some(format!("{}", non_reserved_field_index.unwrap_or(0)))
            };

            sections.push(Section {
                bit_range: range.clone(),
                field_index,
                non_reserved_field_index,
                color_index,
                label,
            });
        }

        let line_widths = if borders {
            WITH_BORDER_WIDTH
        } else {
            NO_BORDER_WIDTH
        };

        let row_byte_size = if data.len().is_multiple_of(4)
            && max_width.is_none_or(|mw| mw >= line_widths[4])
        {
            4
        } else if data.len().is_multiple_of(3) && max_width.is_none_or(|mw| mw >= line_widths[3]) {
            3
        } else if data.len().is_multiple_of(2) && max_width.is_none_or(|mw| mw >= line_widths[2]) {
            2
        } else {
            1
        };

        Self {
            name,
            data,
            data_diff,
            fields,
            sections,
            borders,
            row_byte_size,
        }
    }

    fn total_bits(&self) -> usize {
        self.data.len() * 8
    }

    fn get_bit(&self, bit_index: usize) -> bool {
        if bit_index >= self.total_bits() {
            return false;
        }
        let byte_index = bit_index / 8;
        let bit_offset = bit_index % 8;
        (self.data[byte_index] & 1 << bit_offset) > 0
    }

    fn is_bit_diffed(&self, bit_index: usize) -> bool {
        if let Some(data_diff) = &self.data_diff {
            if bit_index >= self.total_bits() {
                return false;
            }
            let byte_index = bit_index / 8;
            let bit_offset = bit_index % 8;

            let original = (self.data[byte_index] & 1 << bit_offset) > 0;
            let diff = (data_diff[byte_index] & 1 << bit_offset) > 0;

            original != diff
        } else {
            true
        }
    }

    /// Return the *global* section index covering a bit, if any.
    fn section_index_at(&self, bit: usize) -> Option<usize> {
        self.sections
            .iter()
            .position(|s| s.bit_range.start <= bit && bit < s.bit_range.end)
    }

    /// Sections restricted to a given line (8-bit slice). Splits only at line edges.
    fn line_sections(&self, line: usize) -> Vec<Section> {
        let start_bit = line * self.row_byte_size * 8;
        let end_bit = ((line + 1) * self.row_byte_size * 8).min(self.total_bits());
        let mut result = Vec::new();
        for sec in &self.sections {
            if sec.bit_range.end <= start_bit || sec.bit_range.start >= end_bit {
                continue;
            }
            let sub_start = sec.bit_range.start.max(start_bit);
            let sub_end = sec.bit_range.end.min(end_bit);
            let label = if sub_start == sec.bit_range.start {
                sec.label.clone()
            } else {
                None
            };
            result.push(Section {
                bit_range: sub_start..sub_end,
                field_index: sec.field_index,
                non_reserved_field_index: sec.non_reserved_field_index,
                color_index: sec.color_index,
                label,
            });
        }
        result
    }

    /// Build the list of bit positions where the border should have a junction character.
    /// This is the union of current-line section boundaries and (for middle rows) the above-line boundaries.
    fn border_breaks(&self, line: usize, last_line: bool) -> Vec<usize> {
        let start_bit = line * self.row_byte_size * 8;
        let end_bit = ((line + 1) * self.row_byte_size * 8).min(self.total_bits());
        let mut breaks = Vec::<usize>::new();

        // Current line boundaries
        for b in start_bit + 1..end_bit {
            // boundary between b-1 and b
            let left = self.section_index_at(b - 1);
            let right = self.section_index_at(b);
            if left != right {
                breaks.push(b);
            }
        }

        // Above-line boundaries (to show ┴ where needed)
        if !last_line {
            for b in start_bit + 1..end_bit {
                let up_left = self.section_index_at(b - 1 + self.row_byte_size * 8);
                let up_right = self.section_index_at(b + self.row_byte_size * 8);

                if up_left != up_right {
                    breaks.push(b);
                }
            }
        }

        breaks.sort_unstable();
        breaks.dedup();
        breaks
    }

    fn junction_char(&self, last_line: bool, boundary_bit: usize) -> char {
        let left = self.section_index_at(boundary_bit - 1);
        let right = self.section_index_at(boundary_bit);
        let curr_boundary = left != right;
        let above_boundary = if last_line {
            false
        } else {
            let up_left = self.section_index_at(boundary_bit - 1 + self.row_byte_size * 8);
            let up_right = self.section_index_at(boundary_bit + self.row_byte_size * 8);

            up_left != up_right
        };
        match (curr_boundary, above_boundary) {
            (true, true) => '┼',
            (true, false) => '┬',
            (false, true) => '┴',
            (false, false) => '─',
        }
    }

    fn generate_line(
        &self,
        f: &mut fmt::Formatter<'_>,
        line: usize,
        last_line: bool,
    ) -> fmt::Result {
        let start_bit = line * self.row_byte_size * 8;
        let end_bit = ((line + 1) * self.row_byte_size * 8).min(self.total_bits());
        let line_sections = self.line_sections(line);

        // Build border in spans between breakpoints so we can place ┬/┴/┼ exactly at bit boundaries.
        let breaks = self.border_breaks(line, last_line);
        let mut span_starts = Vec::new();
        span_starts.push(start_bit);
        for b in &breaks {
            span_starts.push(*b);
        }

        if self.borders {
            // Border prefix
            if last_line {
                write!(f, "   ┌")?;
            } else {
                write!(f, "   ├")?;
            }

            for (si, span_start) in span_starts.iter().enumerate().rev() {
                let span_end = if si + 1 < span_starts.len() {
                    span_starts[si + 1]
                } else {
                    end_bit
                };
                if span_end <= *span_start {
                    continue;
                }
                let bits_in_span = span_end - *span_start;
                let total_width = bits_in_span * CELL - 1;

                // Which line section covers the span start?
                let sec_opt = line_sections
                    .iter()
                    .find(|s| s.bit_range.contains(span_start));
                if let Some(sec) = sec_opt {
                    if let Some(label) = &sec.label {
                        // Only print label at the *first* span of that section in this line
                        if *span_start == sec.bit_range.start {
                            let effective = if label.len() <= total_width {
                                label.len()
                            } else {
                                total_width
                            };
                            if total_width > effective {
                                write!(f, "{}", "─".repeat(total_width - effective))?;
                            }
                            write!(f, "{DIM}{}{RESET}", &label[..effective])?;
                        } else {
                            write!(f, "{}", "─".repeat(total_width))?;
                        }
                    } else {
                        write!(f, "{}", "─".repeat(total_width))?;
                    }
                } else {
                    write!(f, "{}", "─".repeat(total_width))?;
                }

                // Junction character at the end of span (except at the very end of the line)
                if *span_start % (self.row_byte_size * 8) != 0 {
                    let j = self.junction_char(last_line, *span_start);
                    write!(f, "{j}")?;
                }
            }

            if last_line {
                writeln!(f, "┐")?;
            } else {
                writeln!(f, "┤")?;
            }
        }

        // Data row with inner separators and ellipsis borders
        let continues_left = if end_bit >= self.total_bits() {
            false
        } else {
            self.section_index_at(end_bit - 1).is_some()
                && self.section_index_at(end_bit - 1) == self.section_index_at(end_bit)
        };
        let left_border = if continues_left && self.borders {
            '…'
        } else {
            '│'
        };
        write!(f, "{:02X} {left_border}", line * self.row_byte_size)?;
        if !self.borders {
            write!(f, " ")?;
        }

        for bit in (start_bit..end_bit).rev() {
            if bit < end_bit - 1 {
                let left = self.section_index_at(bit + 1);
                let right = self.section_index_at(bit);
                if left != right && self.borders {
                    write!(f, "│")?;
                } else if (bit + 1).is_multiple_of(8) {
                    write!(f, "{DIM}┆{RESET}")?;
                } else {
                    write!(f, " ")?;
                }
            }

            let bit_value = if self.get_bit(bit) { "1" } else { "0" };
            let bit_style_mod = if !self.is_bit_diffed(bit) { DIM } else { "" };
            let sec_idx = self.section_index_at(bit);
            let space = if self.borders { " " } else { "" };
            if let Some(si) = sec_idx {
                let sec = &self.sections[si];
                let field = &self.fields[sec.field_index];
                if field.reserved {
                    write!(f, "{space}{bit_style_mod}{GRAY}{bit_value}{RESET}{space}")?; // 2 spaces before, 1 after → visible 4
                } else {
                    let color = COLORS[sec.color_index];
                    write!(f, "{space}{bit_style_mod}{color}{bit_value}{RESET}{space}")?;
                }
            } else {
                write!(f, "{space}{bit_style_mod}{bit_value}{RESET}{space}")?;
            }
        }

        let continues_right = if start_bit == 0 {
            false
        } else {
            self.section_index_at(start_bit - 1).is_some()
                && self.section_index_at(start_bit - 1) == self.section_index_at(start_bit)
        };
        let right_border = if continues_right && self.borders {
            '…'
        } else {
            '│'
        };
        if line < self.data.len() {
            if !self.borders {
                write!(f, " ")?;
            }

            write!(f, "{right_border} ")?;

            for i in (0..self.row_byte_size).rev() {
                let byte_index = line * self.row_byte_size + i;
                write!(f, " {YELLOW}{:02X}{RESET}", self.data[byte_index])?;
            }

            if let Some(data_diff) = self.data_diff.as_ref() {
                write!(f, " {DIM}◀{RESET}")?;

                for i in (0..self.row_byte_size).rev() {
                    let byte_index = line * self.row_byte_size + i;
                    write!(f, " {DIM}{YELLOW}{:02X}{RESET}", data_diff[byte_index])?;
                }
            }
        }
        writeln!(f)?;

        // Border suffix
        if self.borders && line == 0 {
            write!(f, "   └")?;
            for (si, span_start) in span_starts.iter().enumerate().rev() {
                let span_end = if si + 1 < span_starts.len() {
                    span_starts[si + 1]
                } else {
                    end_bit
                };
                if span_end <= *span_start {
                    continue;
                }
                let bits_in_span = span_end - *span_start;
                let total_width = bits_in_span * CELL - 1;

                write!(f, "{}", "─".repeat(total_width))?;

                // Junction character at the end of span (except at the very end of the line)
                if *span_start % (self.row_byte_size * 8) != 0 {
                    let j = match self.junction_char(last_line, *span_start) {
                        '┼' | '┬' => '┴',
                        _ => '─',
                    };
                    write!(f, "{j}")?;
                }
            }
            writeln!(f, "┘")?;
        }

        Ok(())
    }

    fn generate_field_legend(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let non_reserved: Vec<(&Section, &Field)> = self
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                (
                    self.sections
                        .iter()
                        .find(|s| s.field_index == i)
                        .expect("A matching section must exist"),
                    f,
                )
            })
            .filter(|(_, f)| !f.reserved)
            .collect();

        if non_reserved.is_empty() {
            return Ok(());
        }

        let max_name_width = non_reserved
            .iter()
            .map(|(_, f)| f.name.chars().count())
            .max()
            .unwrap_or(0);
        let max_base_value_width = non_reserved
            .iter()
            .map(|(_, f)| f.base_value.chars().count())
            .max()
            .unwrap_or(0);
        let max_converted_value_width = non_reserved
            .iter()
            .filter_map(|(_, f)| f.converted_value.as_ref().map(|cv| cv.chars().count()))
            .max();
        let max_base_value_diff_width = non_reserved
            .iter()
            .filter_map(|(_, f)| f.base_value_diff.as_ref().map(|cv| cv.chars().count()))
            .max();
        let max_addr_width = non_reserved
            .iter()
            .map(|(_, f)| {
                f.ranges[0].start.checked_ilog10().unwrap_or(0)
                    + 1
                    + f.ranges[0].end.checked_ilog10().unwrap_or(0)
                    + 1
                    + 1 // The `:`
            })
            .max()
            .unwrap_or(0) as usize;

        for (i, (section, field)) in non_reserved.iter().rev().enumerate() {
            let color = COLORS[section.color_index];
            let last = i + 1 == non_reserved.len();
            let addr = if field.ranges[0].len() == 1 {
                field.ranges[0].start.to_string()
            } else {
                format!(
                    "{addr_h}:{addr_l}",
                    addr_h = field.ranges[0].end - 1,
                    addr_l = field.ranges[0].start,
                )
            };
            write!(
                f,
                "{DIM}{idx:>2} ┆ {addr:^addr_width$} ┆{RESET} {color}{name:<name_width$} {RESET}{DIM}┆{RESET} {bv:<bv_width$} ",
                idx = section.field_index + 1,
                name = field.name,
                name_width = max_name_width,
                bv = field.base_value,
                bv_width = max_base_value_width,
                addr_width = max_addr_width,
            )?;

            if let Some(bv_diff) = &field.base_value_diff {
                write!(
                    f,
                    "{DIM}◀ {bv_diff:<width$}{RESET} ",
                    width = max_base_value_diff_width.unwrap()
                )?;
            } else if let Some(width) = max_base_value_diff_width {
                write!(f, "  {:<width$} ", "")?;
            }

            if max_converted_value_width.is_some() {
                write!(f, "{DIM}┆{RESET} ")?;
            }

            if let Some(cv) = &field.converted_value {
                write!(
                    f,
                    "{YELLOW}{cv:<width$}{RESET} ",
                    width = max_converted_value_width.unwrap()
                )?;
            } else if let Some(width) = max_converted_value_width {
                write!(f, "{:<width$} ", "")?;
            }

            if let Some(Some(cv_diff)) = field.converted_value_diff.as_ref() {
                write!(f, "{DIM}◀ {YELLOW}{cv_diff}{RESET}",)?;
            }

            writeln!(f)?;
            if last {
                writeln!(f)?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for BitdumpFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let arrow_rest = if let Some(name) = &self.name {
            writeln!(f, "   {DIM}╭─ fieldset{RESET} {CYAN}{}{RESET}", name)?;
            format!("{DIM}│{RESET}")
        } else {
            " ".into()
        };

        if self.borders {
            write!(f, "   {arrow_rest}")?;

            for i in (0..self.row_byte_size * 8).rev() {
                let dim = if i.is_multiple_of(2) { DIM } else { "" };
                write!(f, "{dim}{i:^3}{RESET} ")?;
            }
            writeln!(f)?;
        }

        let total_bits = self.total_bits();
        let total_lines = total_bits.div_ceil(self.row_byte_size * 8);
        for line in (0..total_lines).rev() {
            self.generate_line(f, line, line == total_lines - 1)?;
        }

        self.generate_field_legend(f)
    }
}
