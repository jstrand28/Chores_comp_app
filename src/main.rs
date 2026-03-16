use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use eframe::egui::{
    self, Button, Color32, ComboBox, CornerRadius, Frame, Grid, ProgressBar, RichText,
    ScrollArea, Stroke,
};
use serde::{Deserialize, Serialize};

const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const CHORES: [&str; 13] = [
    "Dishes",
    "Put Away Dishes",
    "Litter Box",
    "Misc. Pick Up",
    "Laundry",
    "Put Away Clothes",
    "Make Bed",
    "Vacuum",
    "Trash",
    "Clear Out Fridge",
    "Mop",
    "Clean Bedding",
    "Recycling",
];

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1560.0, 860.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Chores Companion",
        options,
        Box::new(|_creation_context| Ok(Box::<ChoresApp>::default())),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Assignee {
    Rachael,
    Justin,
    Both,
}

impl Assignee {
    const ALL: [Self; 3] = [Self::Rachael, Self::Justin, Self::Both];

    fn label(self) -> &'static str {
        match self {
            Self::Rachael => "Rachael",
            Self::Justin => "Justin",
            Self::Both => "Both",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            Self::Rachael => "R",
            Self::Justin => "J",
            Self::Both => "B",
        }
    }

    fn color(self) -> Color32 {
        match self {
            Self::Rachael => Color32::from_rgb(254, 196, 209),
            Self::Justin => Color32::from_rgb(177, 202, 241),
            Self::Both => Color32::from_rgb(195, 179, 226),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Entry,
    Summary,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedWeek {
    #[serde(default = "default_save_name")]
    save_name: String,
    #[serde(default)]
    saved_at_unix: u64,
    week_assignments: Vec<Vec<Option<Assignee>>>,
}

struct ArchivedWeek {
    file_name: String,
    data: PersistedWeek,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SummaryScope {
    CurrentWeek,
    AllTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingOverwriteAction {
    SaveOnly,
    SaveAndRun,
}

fn default_save_name() -> String {
    "current_week".to_owned()
}

struct ChoresApp {
    selected_assignee: Assignee,
    screen: Screen,
    summary_scope: SummaryScope,
    selected_chore_tab: usize,
    week_assignments: Vec<Vec<Option<Assignee>>>,
    save_file_name: String,
    archived_weeks: Vec<ArchivedWeek>,
    selected_archive_file: String,
    pending_overwrite: Option<PendingOverwriteAction>,
    status_message: Option<String>,
}

impl Default for ChoresApp {
    fn default() -> Self {
        let mut app = Self {
            selected_assignee: Assignee::Rachael,
            screen: Screen::Entry,
            summary_scope: SummaryScope::CurrentWeek,
            selected_chore_tab: 0,
            week_assignments: vec![vec![None; CHORES.len()]; DAYS.len()],
            save_file_name: String::new(),
            archived_weeks: Vec::new(),
            selected_archive_file: String::new(),
            pending_overwrite: None,
            status_message: None,
        };

        match app.load_week() {
            Ok(true) => {
                app.status_message = Some("Loaded saved week from disk.".to_owned());
            }
            Ok(false) => {}
            Err(error) => {
                app.status_message = Some(error);
            }
        }

        match app.refresh_archived_weeks() {
            Ok(()) => {}
            Err(error) => {
                app.status_message = Some(error);
            }
        }

        app
    }
}

impl ChoresApp {
    fn data_directory() -> PathBuf {
        if let Ok(current_dir) = std::env::current_dir() {
            return current_dir.join("Chore_data");
        }

        PathBuf::from("Chore_data")
    }

    fn current_week_file_path() -> PathBuf {
        Self::data_directory().join("current_week.json")
    }

    fn archive_file_path(file_stem: &str) -> PathBuf {
        Self::data_directory().join(format!("{file_stem}.json"))
    }

    fn current_unix_timestamp() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0)
    }

    fn sanitize_file_name(file_name: &str) -> String {
        let sanitized: String = file_name
            .trim()
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                    character
                } else {
                    '_'
                }
            })
            .collect();

        let sanitized = sanitized.trim_matches('_');
        if sanitized.is_empty() {
            format!("week_{}", Self::current_unix_timestamp())
        } else {
            sanitized.to_owned()
        }
    }

    fn default_assignments() -> Vec<Vec<Option<Assignee>>> {
        vec![vec![None; CHORES.len()]; DAYS.len()]
    }

    fn validate_assignments(assignments: &[Vec<Option<Assignee>>]) -> bool {
        assignments.len() == DAYS.len()
            && assignments.iter().all(|row| row.len() == CHORES.len())
    }

    fn reset_week(&mut self) {
        self.week_assignments = Self::default_assignments();
        self.save_current_week_with_status("Week cleared and current_week.json updated.");
    }

    fn write_week_file(&self, path: &Path, save_name: String, saved_at_unix: u64) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create save folder: {error}"))?;
        }

        let saved = PersistedWeek {
            save_name,
            saved_at_unix,
            week_assignments: self.week_assignments.clone(),
        };

        let contents = serde_json::to_string_pretty(&saved)
            .map_err(|error| format!("Could not serialize week: {error}"))?;

        fs::write(&path, contents).map_err(|error| format!("Could not save week: {error}"))
    }

    fn save_current_week(&self) -> Result<(), String> {
        let path = Self::current_week_file_path();
        let save_name = if self.save_file_name.trim().is_empty() {
            "current_week".to_owned()
        } else {
            self.save_file_name.trim().to_owned()
        };

        self.write_week_file(&path, save_name, Self::current_unix_timestamp())
    }

    fn archive_week_snapshot(&mut self) -> Result<(PathBuf, bool), String> {
        let base_name = Self::sanitize_file_name(&self.save_file_name);
        let path = Self::archive_file_path(&base_name);
        let existed = path.exists();
        self.write_week_file(&path, base_name, Self::current_unix_timestamp())?;
        self.refresh_archived_weeks()?;
        Ok((path, existed))
    }

    fn load_week(&mut self) -> Result<bool, String> {
        let path = Self::current_week_file_path();
        if !path.exists() {
            return Ok(false);
        }

        let contents = fs::read_to_string(&path)
            .map_err(|error| format!("Could not read save file: {error}"))?;
        let saved: PersistedWeek = serde_json::from_str(&contents)
            .map_err(|error| format!("Could not parse save file: {error}"))?;

        if !Self::validate_assignments(&saved.week_assignments) {
            return Err("Save file shape does not match the current app layout.".to_owned());
        }

        self.week_assignments = saved.week_assignments;
        if !saved.save_name.trim().is_empty() && saved.save_name != "current_week" {
            self.save_file_name = saved.save_name;
        }
        Ok(true)
    }

    fn refresh_archived_weeks(&mut self) -> Result<(), String> {
        let directory = Self::data_directory();
        if !directory.exists() {
            self.archived_weeks.clear();
            return Ok(());
        }

        let previous_selection = self.selected_archive_file.clone();
        let mut archived_weeks = Vec::new();
        let entries = fs::read_dir(&directory)
            .map_err(|error| format!("Could not read Chore_data folder: {error}"))?;

        for entry in entries {
            let entry = entry.map_err(|error| format!("Could not read saved week entry: {error}"))?;
            let path = entry.path();
            let is_json = path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| extension.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            let is_current_week = path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .map(|file_name| file_name.eq_ignore_ascii_case("current_week.json"))
                .unwrap_or(false);

            if !is_json || is_current_week {
                continue;
            }

            let contents = match fs::read_to_string(&path) {
                Ok(contents) => contents,
                Err(_) => continue,
            };
            let saved = match serde_json::from_str::<PersistedWeek>(&contents) {
                Ok(saved) if Self::validate_assignments(&saved.week_assignments) => saved,
                _ => continue,
            };

            let file_name = path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .unwrap_or_default()
                .to_owned();

            archived_weeks.push(ArchivedWeek {
                file_name,
                data: saved,
            });
        }

        archived_weeks.sort_by_key(|week| week.data.saved_at_unix);
        self.archived_weeks = archived_weeks;
        self.selected_archive_file = if self
            .archived_weeks
            .iter()
            .any(|week| week.file_name == previous_selection)
        {
            previous_selection
        } else {
            self.archived_weeks
                .last()
                .map(|week| week.file_name.clone())
                .unwrap_or_default()
        };
        Ok(())
    }

    fn save_current_week_with_status(&mut self, success_message: &str) {
        match self.save_current_week() {
            Ok(()) => {
                self.status_message = Some(success_message.to_owned());
            }
            Err(error) => {
                self.status_message = Some(error);
            }
        }
    }

    fn archive_and_save_with_status(&mut self, success_message: &str) {
        if let Err(error) = self.save_current_week() {
            self.status_message = Some(error);
            return;
        }

        match self.archive_week_snapshot() {
            Ok((path, existed)) => {
                let file_name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("saved file");
                let action = if existed { "Updated" } else { "Saved" };
                self.status_message = Some(format!("{success_message} {action} snapshot {file_name}."));
            }
            Err(error) => {
                self.status_message = Some(error);
            }
        }
    }

    fn archive_target_exists(&self) -> bool {
        let base_name = Self::sanitize_file_name(&self.save_file_name);
        Self::archive_file_path(&base_name).exists()
    }

    fn handle_archive_action(&mut self, action: PendingOverwriteAction) {
        if self.archive_target_exists() {
            self.pending_overwrite = Some(action);
            return;
        }

        self.execute_archive_action(action);
    }

    fn execute_archive_action(&mut self, action: PendingOverwriteAction) {
        match action {
            PendingOverwriteAction::SaveOnly => {
                self.archive_and_save_with_status("Saved current week.");
            }
            PendingOverwriteAction::SaveAndRun => {
                self.archive_and_save_with_status("Saved current week and opened summary.");
                self.summary_scope = SummaryScope::CurrentWeek;
                self.screen = Screen::Summary;
            }
        }
    }

    fn load_archived_week(&mut self) -> Result<bool, String> {
        let selected_file = self.selected_archive_file.clone();
        let Some(archived_week) = self
            .archived_weeks
            .iter()
            .find(|week| week.file_name == selected_file)
        else {
            return Ok(false);
        };

        self.week_assignments = archived_week.data.week_assignments.clone();
        self.save_file_name = archived_week.data.save_name.clone();
        self.save_current_week()?;
        Ok(true)
    }

    fn set_assignment(&mut self, day_index: usize, chore_index: usize, assignment: Option<Assignee>) {
        self.week_assignments[day_index][chore_index] = assignment;
        self.save_current_week_with_status("Updated current_week.json with latest changes.");
    }

    fn counts_for_chore(&self, chore_index: usize) -> [usize; 3] {
        let mut counts = [0_usize; 3];

        for row in &self.week_assignments {
            match row[chore_index] {
                Some(Assignee::Rachael) => counts[0] += 1,
                Some(Assignee::Justin) => counts[1] += 1,
                Some(Assignee::Both) => counts[2] += 1,
                None => {}
            }
        }

        counts
    }

    fn overall_counts(&self) -> [usize; 3] {
        let mut counts = [0_usize; 3];

        for row in &self.week_assignments {
            for assignment in row {
                match assignment {
                    Some(Assignee::Rachael) => counts[0] += 1,
                    Some(Assignee::Justin) => counts[1] += 1,
                    Some(Assignee::Both) => counts[2] += 1,
                    None => {}
                }
            }
        }

        counts
    }

    fn counts_for_chore_in_archives(&self, chore_index: usize) -> [usize; 3] {
        let mut counts = [0_usize; 3];

        for week in &self.archived_weeks {
            for row in &week.data.week_assignments {
                match row[chore_index] {
                    Some(Assignee::Rachael) => counts[0] += 1,
                    Some(Assignee::Justin) => counts[1] += 1,
                    Some(Assignee::Both) => counts[2] += 1,
                    None => {}
                }
            }
        }

        counts
    }

    fn overall_archive_counts(&self) -> [usize; 3] {
        let mut counts = [0_usize; 3];

        for week in &self.archived_weeks {
            for row in &week.data.week_assignments {
                for assignment in row {
                    match assignment {
                        Some(Assignee::Rachael) => counts[0] += 1,
                        Some(Assignee::Justin) => counts[1] += 1,
                        Some(Assignee::Both) => counts[2] += 1,
                        None => {}
                    }
                }
            }
        }

        counts
    }

    fn total_filled_assignments(&self) -> usize {
        self.week_assignments
            .iter()
            .flatten()
            .filter(|assignment| assignment.is_some())
            .count()
    }

    fn total_archived_assignments(&self) -> usize {
        self.archived_weeks
            .iter()
            .flat_map(|week| week.data.week_assignments.iter())
            .flatten()
            .filter(|assignment| assignment.is_some())
            .count()
    }

    fn show_status(&self, ui: &mut egui::Ui) {
        if let Some(message) = &self.status_message {
            ui.add_space(6.0);
            ui.label(RichText::new(message).color(Color32::from_rgb(90, 140, 110)));
        }
    }

    fn summary_card(ui: &mut egui::Ui, title: &str, value: usize, subtitle: &str, color: Color32) {
        Frame::group(ui.style())
            .fill(color.linear_multiply(0.18))
            .stroke(Stroke::new(1.0, color))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.label(RichText::new(title).strong().color(color));
                ui.add_space(4.0);
                ui.heading(value.to_string());
                ui.label(subtitle);
            });
    }

    fn show_overall_summary(
        &self,
        ui: &mut egui::Ui,
        title: &str,
        subtitle: &str,
        counts: [usize; 3],
        total_filled: usize,
        total_slots: usize,
    ) {
        let people = [
            ("Rachael", counts[0], Assignee::Rachael.color()),
            ("Justin", counts[1], Assignee::Justin.color()),
            ("Both", counts[2], Assignee::Both.color()),
        ];

        ui.heading(title);
        ui.label(subtitle);
        ui.label(format!("{total_filled} of {total_slots} chore slots have an assignment."));
        ui.add_space(8.0);

        ui.columns(3, |columns| {
            for (column, (label, value, color)) in columns.iter_mut().zip(people) {
                let share = if total_filled == 0 {
                    "No assignments yet".to_owned()
                } else {
                    format!("{:.0}% of assigned chores", value as f32 / total_filled as f32 * 100.0)
                };

                Self::summary_card(column, label, value, &share, color);
            }
        });

        ui.add_space(12.0);
        for (label, value, color) in people {
            let fraction = if total_slots == 0 {
                0.0
            } else {
                value as f32 / total_slots as f32
            };

            ui.label(format!("{label}: {value} total assignment(s)"));
            ui.add(
                ProgressBar::new(fraction)
                    .desired_width(620.0)
                    .fill(color)
                    .text(format!("{value} / {total_slots} total slots")),
            );
            ui.add_space(6.0);
        }
    }

    fn show_summary_scope_picker(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.summary_scope, SummaryScope::CurrentWeek, "This Week");
            ui.selectable_value(&mut self.summary_scope, SummaryScope::AllTime, "All Time");
        });
    }

    fn show_save_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Save as file name:");
            ui.text_edit_singleline(&mut self.save_file_name);
        });
    }

    fn show_archive_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Saved week:");

            let selected_text = if self.selected_archive_file.is_empty() {
                "No saved week selected"
            } else {
                self.selected_archive_file.as_str()
            };

            ComboBox::from_id_salt("archived_week_selector")
                .selected_text(selected_text)
                .show_ui(ui, |ui| {
                    for archived_week in &self.archived_weeks {
                        ui.selectable_value(
                            &mut self.selected_archive_file,
                            archived_week.file_name.clone(),
                            archived_week.file_name.as_str(),
                        );
                    }
                });

            if ui.button("Load Saved Week").clicked() {
                self.status_message = match self.load_archived_week() {
                    Ok(true) => Some(format!(
                        "Loaded {} into the current week.",
                        self.selected_archive_file
                    )),
                    Ok(false) => Some("Choose a saved week from Chore_data first.".to_owned()),
                    Err(error) => Some(error),
                };
            }

            if ui.button("Refresh Saved Weeks").clicked() {
                self.status_message = match self.refresh_archived_weeks() {
                    Ok(()) => Some(format!(
                        "Found {} archived week file(s) in Chore_data.",
                        self.archived_weeks.len()
                    )),
                    Err(error) => Some(error),
                };
            }
        });
    }

    fn show_overwrite_confirmation(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending_overwrite else {
            return;
        };

        let file_name = format!("{}.json", Self::sanitize_file_name(&self.save_file_name));

        egui::Window::new("Confirm Overwrite")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!("{file_name} already exists in Chore_data."));
                ui.label("Overwrite the existing saved week with the current data?");
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if ui.button("Overwrite").clicked() {
                        self.pending_overwrite = None;
                        self.execute_archive_action(action);
                    }

                    if ui.button("Cancel").clicked() {
                        self.pending_overwrite = None;
                        self.status_message = Some("Save canceled. Existing archived file was not changed.".to_owned());
                    }
                });
            });
    }

    fn entry_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Weekly Chore Tracker");
            ui.add_space(8.0);

            self.show_save_controls(ui);
            ui.add_space(8.0);
            self.show_archive_controls(ui);
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Current selection:");
                ComboBox::from_id_salt("assignee_selector")
                    .selected_text(self.selected_assignee.label())
                    .show_ui(ui, |ui| {
                        for assignee in Assignee::ALL {
                            ui.selectable_value(
                                &mut self.selected_assignee,
                                assignee,
                                assignee.label(),
                            );
                        }
                    });

                if ui.button("Run").clicked() {
                    self.handle_archive_action(PendingOverwriteAction::SaveAndRun);
                }

                if ui.button("Save").clicked() {
                    self.handle_archive_action(PendingOverwriteAction::SaveOnly);
                }

                if ui.button("Load").clicked() {
                    self.status_message = match self.load_week() {
                        Ok(true) => Some("Loaded saved week from disk.".to_owned()),
                        Ok(false) => Some("No saved week found yet.".to_owned()),
                        Err(error) => Some(error),
                    };
                }

                if ui.button("Clear Week").clicked() {
                    self.reset_week();
                }
            });

            ui.add_space(8.0);
            ui.label("Click a chore cell to assign the currently selected person for that chore and day.");
            ui.label("Right-click a cell to clear that assignment.");
            ui.label("R = Rachael, J = Justin, B = Both");
            ui.label(format!("Current week file: {}", Self::current_week_file_path().display()));
            ui.label(format!("Archive folder: {}", Self::data_directory().display()));
            self.show_status(ui);
            ui.add_space(10.0);

            ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                Grid::new("chores_grid")
                    .striped(true)
                    .spacing([8.0, 8.0])
                    .min_col_width(84.0)
                    .show(ui, |ui| {
                        ui.strong("Chore");
                        for day in DAYS {
                            ui.label(RichText::new(day).strong());
                        }
                        ui.end_row();

                        for (chore_index, chore) in CHORES.iter().enumerate() {
                            ui.label(RichText::new(*chore).strong());

                            for day_index in 0..DAYS.len() {
                                let assignment = self.week_assignments[day_index][chore_index];
                                let (text, fill) = match assignment {
                                    Some(assignee) => (assignee.short_label(), assignee.color()),
                                    None => ("-", Color32::from_gray(60)),
                                };

                                let button = Button::new(RichText::new(text).color(Color32::WHITE))
                                    .min_size(egui::vec2(44.0, 28.0))
                                    .fill(fill);

                                let response = ui.add(button);
                                if response.clicked() {
                                    self.set_assignment(day_index, chore_index, Some(self.selected_assignee));
                                }
                                if response.secondary_clicked() {
                                    self.set_assignment(day_index, chore_index, None);
                                }
                            }

                            ui.end_row();
                        }
                    });
            });
        });
    }

    fn summary_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Back").clicked() {
                    self.screen = Screen::Entry;
                }

                if ui.button("Save").clicked() {
                    self.handle_archive_action(PendingOverwriteAction::SaveOnly);
                }

                if ui.button("Load").clicked() {
                    self.status_message = match self.load_week() {
                        Ok(true) => Some("Loaded saved week from disk.".to_owned()),
                        Ok(false) => Some("No saved week found yet.".to_owned()),
                        Err(error) => Some(error),
                    };
                }

                ui.heading("Chore Summary");
            });

            ui.add_space(10.0);
            self.show_save_controls(ui);
            ui.add_space(8.0);
            self.show_archive_controls(ui);
            ui.add_space(8.0);
            self.show_summary_scope_picker(ui);
            ui.add_space(10.0);
            self.show_status(ui);

            let (summary_title, summary_subtitle, counts, total_filled, total_slots, chore_counts, chore_denominator) =
                match self.summary_scope {
                    SummaryScope::CurrentWeek => (
                        "Weekly Totals Across All Chores".to_owned(),
                        "This view uses the current working week loaded in the app.".to_owned(),
                        self.overall_counts(),
                        self.total_filled_assignments(),
                        DAYS.len() * CHORES.len(),
                        self.counts_for_chore(self.selected_chore_tab),
                        DAYS.len(),
                    ),
                    SummaryScope::AllTime => (
                        "All-Time Totals Across Saved Weeks".to_owned(),
                        format!(
                            "This view combines {} archived week file(s) from the Chore_data folder.",
                            self.archived_weeks.len()
                        ),
                        self.overall_archive_counts(),
                        self.total_archived_assignments(),
                        self.archived_weeks.len() * DAYS.len() * CHORES.len(),
                        self.counts_for_chore_in_archives(self.selected_chore_tab),
                        self.archived_weeks.len() * DAYS.len(),
                    ),
                };

            self.show_overall_summary(
                ui,
                &summary_title,
                &summary_subtitle,
                counts,
                total_filled,
                total_slots,
            );
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);
            ui.label("Choose a chore tab to see how many times each assignment appears in the selected analysis tab.");
            ui.add_space(8.0);

            ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, chore) in CHORES.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_chore_tab, index, *chore);
                    }
                });
            });

            ui.separator();
            ui.add_space(10.0);

            let chart = [
                ("Rachael", chore_counts[0], Assignee::Rachael.color()),
                ("Justin", chore_counts[1], Assignee::Justin.color()),
                ("Both", chore_counts[2], Assignee::Both.color()),
            ];

            ui.heading(CHORES[self.selected_chore_tab]);
            ui.label(format!("Counts are based on {chore_denominator} day slot(s) for this chore."));
            ui.add_space(10.0);

            for (label, value, color) in chart {
                ui.label(format!("{label}: {value} time(s)"));
                ui.add(
                    ProgressBar::new(if chore_denominator == 0 {
                        0.0
                    } else {
                        value as f32 / chore_denominator as f32
                    })
                        .desired_width(620.0)
                        .fill(color)
                        .text(format!("{value} / {chore_denominator}")),
                );
                ui.add_space(8.0);
            }
        });
    }
}

impl eframe::App for ChoresApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        match self.screen {
            Screen::Entry => self.entry_screen(ctx),
            Screen::Summary => self.summary_screen(ctx),
        }

        self.show_overwrite_confirmation(ctx);
    }
}
