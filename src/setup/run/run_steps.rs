use crate::output::Event;
use crate::setup::report::{StepReport, StepReports};
use crate::step::Step;

/// The steps of a run and what they reported so far.
#[derive(Debug, Clone)]
pub struct RunSteps {
    /// The steps the plan expects, shown before the run announces them.
    expected: Vec<Step>,
    /// How many steps the run says it has; 0 until it says so.
    total: usize,
    reports: StepReports,
}

impl RunSteps {
    #[must_use]
    pub fn new(expected: Vec<Step>) -> Self {
        Self {
            expected,
            total: 0,
            reports: StepReports::default(),
        }
    }

    pub fn absorb(&mut self, event: Event) {
        if let Event::Step { total, .. } = event {
            self.total = total;
        }
        self.reports.absorb(event);
    }

    #[must_use]
    pub fn reports(&self) -> &StepReports {
        &self.reports
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.total.max(self.expected.len()).max(self.reports.len())
    }

    /// The id of a step, also before it reported; `…` if nobody named it yet.
    #[must_use]
    pub fn name(&self, index: usize) -> &'static str {
        let announced = self.reports.get(index).map(StepReport::id);
        announced
            .or(self.expected.get(index).copied())
            .map_or("…", Step::id)
    }
}
