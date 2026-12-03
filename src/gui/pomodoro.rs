use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SprintPhase {
    Focus,
    Break,
}

impl SprintPhase {
    pub fn total_secs(self) -> u64 {
        match self {
            Self::Focus => 25 * 60,
            Self::Break => 5 * 60,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Focus => lang.pick("Odak", "Focus"),
            Self::Break => lang.pick("Mola", "Break"),
        }
    }
}

/// Built-in Pomodoro focus sprint timer rendered inside the Studio sidebar.
#[derive(Clone, Debug)]
pub struct FocusTimer {
    pub phase: SprintPhase,
    pub running: bool,
    pub remaining_secs: u64,
    pub completed_sprints: u32,
}

impl Default for FocusTimer {
    fn default() -> Self {
        Self {
            phase: SprintPhase::Focus,
            running: false,
            remaining_secs: SprintPhase::Focus.total_secs(),
            completed_sprints: 0,
        }
    }
}

impl FocusTimer {
    pub fn toggle(&mut self) {
        self.running = !self.running;
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.remaining_secs = self.phase.total_secs();
    }

    pub fn switch_phase(&mut self) {
        self.running = false;
        self.phase = match self.phase {
            SprintPhase::Focus => SprintPhase::Break,
            SprintPhase::Break => SprintPhase::Focus,
        };
        self.remaining_secs = self.phase.total_secs();
    }

    /// Advances the timer by one second when active. Returns `Some(finished_phase)`
    /// when a phase finishes and automatically transitions to the next phase.
    pub fn tick_one_sec(&mut self) -> Option<SprintPhase> {
        if !self.running {
            return None;
        }
        if self.remaining_secs > 1 {
            self.remaining_secs -= 1;
            return None;
        }
        let finished = self.phase;
        if finished == SprintPhase::Focus {
            self.completed_sprints += 1;
        }
        self.phase = match finished {
            SprintPhase::Focus => SprintPhase::Break,
            SprintPhase::Break => SprintPhase::Focus,
        };
        self.remaining_secs = self.phase.total_secs();
        self.running = false;
        Some(finished)
    }

    pub fn progress_pct(&self) -> f32 {
        let total = self.phase.total_secs() as f32;
        if total <= 0.0 {
            return 0.0;
        }
        let elapsed = (self.phase.total_secs().saturating_sub(self.remaining_secs)) as f32;
        ((elapsed / total) * 100.0).clamp(0.0, 100.0)
    }

    pub fn clock(&self) -> String {
        format!(
            "{:02}:{:02}",
            self.remaining_secs / 60,
            self.remaining_secs % 60
        )
    }
}
