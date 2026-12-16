use crate::law::Law;
use crate::read_as::{self, Clause, Counts, Warning};
use crate::{reading, relative_ref, structure, terms, text};

pub struct LocalFindings {
    pub counts: Counts,
    pub readings: reading::Counts,
    pub warnings: Vec<Warning>,
    pub clauses: Vec<Clause>,
    pub reading_groups: Vec<reading::Group>,
}

/// Run the rules that can check a law without looking at other laws.
pub fn law(law: &Law) -> LocalFindings {
    let (counts, quotations, clauses) = read_as::check(law);
    let (readings, mut warnings, reading_groups) = reading::check(law, &clauses);
    warnings.extend(quotations);
    warnings.extend(relative_ref::check(law));
    warnings.extend(structure::check(law));
    warnings.extend(terms::check(law));
    warnings.extend(text::check(law));
    LocalFindings {
        counts,
        readings,
        warnings,
        clauses,
        reading_groups,
    }
}
