#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod update;

use chrono::Local;
use eframe::egui;
use model::*;
use std::path::PathBuf;
use update::{Status, Updater};

const DONATE_URL: &str = "https://ko-fi.com/futureflow";
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Ward's IOUs")
        .with_app_id("money-owed")
        .with_inner_size([980.0, 640.0])
        .with_min_inner_size([700.0, 420.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Ward's IOUs",
        options,
        Box::new(|_cc| Ok(Box::new(App::new(default_data_path())))),
    )
}

/// The pop-up form for Add Payment / Add Charge.
struct EntryForm {
    kind: EntryKind,
    amount: String,
    date: String,
    note: String,
    error: Option<String>,
}

/// The pop-up form for a new loan.
struct NewLoanForm {
    person: String,
    name: String,
    direction: Direction,
    error: Option<String>,
}

/// The settings window: the selected loan (if there is one) and app updates.
#[derive(Default)]
struct SettingsForm {
    person: String,
    name: String,
    direction: Direction,
    starting_balance: String,
    error: Option<String>,
    confirm_delete: bool,
}

struct App {
    path: PathBuf,
    data: Data,
    file_bytes: u64,
    /// Set if the data file could not be read: saving is blocked so nothing is overwritten.
    load_error: Option<String>,
    save_error: Option<String>,
    selected: Option<u64>,
    balance_input: String,
    balance_error: Option<String>,
    entry_form: Option<EntryForm>,
    new_loan_form: Option<NewLoanForm>,
    settings_form: Option<SettingsForm>,
    confirm_delete_entry: Option<u64>,
    updater: Updater,
}

impl App {
    fn new(path: PathBuf) -> Self {
        let (data, load_error) = match load(&path) {
            Ok(d) => (d, None),
            Err(e) => (Data::default(), Some(e)),
        };
        let selected = data.people().first().and_then(|(_, loans)| loans.first().map(|l| l.id));
        App {
            file_bytes: file_size(&path),
            updater: Updater::new(path.with_file_name("update.log")),
            path,
            data,
            load_error,
            save_error: None,
            selected,
            balance_input: String::new(),
            balance_error: None,
            entry_form: None,
            new_loan_form: None,
            settings_form: None,
            confirm_delete_entry: None,
        }
    }

    fn persist(&mut self) {
        if self.load_error.is_some() {
            self.save_error = Some("Not saved: fix the data file problem above first.".into());
            return;
        }
        match save(&self.path, &self.data) {
            Ok(bytes) => {
                self.file_bytes = bytes;
                self.save_error = None;
            }
            Err(e) => self.save_error = Some(e),
        }
    }

    fn select(&mut self, id: u64) {
        self.selected = Some(id);
        self.balance_input.clear();
        self.balance_error = None;
        self.confirm_delete_entry = None;
    }

    fn today() -> String {
        Local::now().date_naive().format("%Y-%m-%d").to_string()
    }

    // ---------- panels ----------

    fn warnings(&mut self, ui: &mut egui::Ui) {
        if let Some(e) = &self.load_error {
            ui.colored_label(egui::Color32::from_rgb(220, 60, 60), format!("⚠ {e}"));
            ui.label("The app will not save until this is fixed, so your file is not overwritten.");
        }
        if let Some(e) = &self.save_error {
            ui.colored_label(egui::Color32::from_rgb(220, 60, 60), format!("⚠ {e}"));
        }
        if self.file_bytes >= STRONG_WARN_BYTES {
            ui.colored_label(
                egui::Color32::from_rgb(220, 60, 60),
                format!(
                    "⚠ Your data file is {}. That is very large and may slow the app. \
                     Consider deleting loans that are paid off.",
                    format_size(self.file_bytes)
                ),
            );
        } else if self.file_bytes >= WARN_BYTES {
            ui.colored_label(
                egui::Color32::from_rgb(210, 150, 20),
                format!(
                    "⚠ Your data file is {}. It is getting large; consider deleting loans that are paid off.",
                    format_size(self.file_bytes)
                ),
            );
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.heading("Accounts");
        if ui.button("+ New Loan").clicked() {
            self.new_loan_form = Some(NewLoanForm {
                person: String::new(),
                name: String::new(),
                direction: Direction::TheyOweMe,
                error: None,
            });
        }
        egui::Panel::bottom("donate").show(ui, |ui| {
            ui.add_space(4.0);
            ui.hyperlink_to("♥ Donate", DONATE_URL)
                .on_hover_text(format!("Support Ward's IOUs: opens {DONATE_URL}"));
        });
        ui.separator();
        let mut clicked = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (person, loans) in self.data.people() {
                let total = net_total_cents(&loans);
                let header = format!("{person}   {}", describe_net(total));
                egui::CollapsingHeader::new(egui::RichText::new(header).strong())
                    .id_salt(person.to_lowercase())
                    .default_open(true)
                    .show(ui, |ui| {
                        for loan in loans {
                            let text = format!(
                                "{}   {}",
                                if loan.name.is_empty() { "Loan" } else { &loan.name },
                                if loan.starting_balance_cents.is_some() {
                                    describe_net(loan.signed_balance_cents())
                                } else {
                                    "no balance yet".to_string()
                                }
                            );
                            if ui.selectable_label(self.selected == Some(loan.id), text).clicked() {
                                clicked = Some(loan.id);
                            }
                        }
                    });
            }
            if self.data.loans.is_empty() {
                ui.label("No loans yet. Click + New Loan to start.");
            }
        });
        if let Some(id) = clicked {
            self.select(id);
        }
    }

    fn central(&mut self, ui: &mut egui::Ui) {
        self.warnings(ui);
        let Some(loan) = self.selected.and_then(|id| self.data.loan(id)).cloned() else {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.heading("Ward's IOUs");
                ui.label("Pick a loan on the left, or click + New Loan.");
                ui.add_space(8.0);
                if ui.button("Settings").clicked() {
                    self.settings_form = Some(SettingsForm::default());
                }
            });
            return;
        };

        ui.add_space(6.0);
        ui.heading(format!(
            "{} — {}",
            loan.person,
            if loan.name.is_empty() { "Loan" } else { &loan.name }
        ));
        ui.label(loan.direction.label());
        ui.add_space(8.0);

        let has_balance = loan.starting_balance_cents.is_some();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Balance:").size(20.0));
            if has_balance {
                // After the first entry the box becomes a read-only balance tracker.
                let mut shown = format_money(loan.balance_cents());
                ui.add(
                    egui::TextEdit::singleline(&mut shown)
                        .interactive(false)
                        .font(egui::TextStyle::Heading)
                        .text_color(ui.visuals().strong_text_color())
                        .desired_width(180.0),
                )
                .on_hover_text("Payments and charges update this. To change the starting balance, use Settings.");
            } else {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.balance_input)
                        .hint_text("Starting balance")
                        .font(egui::TextStyle::Heading)
                        .desired_width(180.0),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Set").clicked() || enter {
                    match parse_money(&self.balance_input) {
                        Ok(cents) => {
                            if let Some(l) = self.data.loan_mut(loan.id) {
                                l.starting_balance_cents = Some(cents);
                                l.starting_date = Some(Local::now().date_naive());
                            }
                            self.balance_input.clear();
                            self.balance_error = None;
                            self.persist();
                        }
                        Err(e) => self.balance_error = Some(e),
                    }
                }
            }
            ui.add_space(16.0);
            let big = |t: &str| egui::Button::new(egui::RichText::new(t).size(16.0));
            if ui.add_enabled(has_balance, big("Add Payment")).clicked() {
                self.open_entry_form(EntryKind::Payment);
            }
            if ui.add_enabled(has_balance, big("Add Charge")).clicked() {
                self.open_entry_form(EntryKind::Charge);
            }
            ui.add_space(16.0);
            if ui.button("Settings").clicked() {
                self.settings_form = Some(SettingsForm {
                    person: loan.person.clone(),
                    name: loan.name.clone(),
                    direction: loan.direction,
                    starting_balance: loan
                        .starting_balance_cents
                        .map(|c| format!("{}.{:02}", c / 100, c % 100))
                        .unwrap_or_default(),
                    error: None,
                    confirm_delete: false,
                });
            }
        });
        if let Some(e) = &self.balance_error {
            ui.colored_label(egui::Color32::from_rgb(220, 60, 60), e);
        }
        if !has_balance {
            ui.label("Type the starting balance and press Set. After that it can only be changed in Settings.");
        }

        ui.add_space(12.0);
        ui.separator();
        ui.heading("History");
        self.history(ui, &loan);
    }

    fn history(&mut self, ui: &mut egui::Ui, loan: &Loan) {
        let mut delete = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("history")
                .striped(true)
                .num_columns(6)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    for h in ["Date", "Type", "Amount", "Balance after", "Note", ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (entry, after) in loan.history().into_iter().rev() {
                        ui.label(entry.date.format("%Y-%m-%d").to_string());
                        let (color, sign) = match entry.kind {
                            EntryKind::Payment => (egui::Color32::from_rgb(60, 170, 100), "−"),
                            EntryKind::Charge => (egui::Color32::from_rgb(230, 110, 80), "+"),
                        };
                        ui.colored_label(color, entry.kind.label());
                        ui.colored_label(color, format!("{sign}{}", format_money(entry.amount_cents)));
                        ui.label(format_money(after));
                        ui.label(&entry.note);
                        if self.confirm_delete_entry == Some(entry.id) {
                            ui.horizontal(|ui| {
                                if ui.button("Really delete").clicked() {
                                    delete = Some(entry.id);
                                }
                                if ui.button("Keep").clicked() {
                                    self.confirm_delete_entry = None;
                                }
                            });
                        } else if ui.small_button("Delete").clicked() {
                            self.confirm_delete_entry = Some(entry.id);
                        }
                        ui.end_row();
                    }
                    if let Some(start) = loan.starting_balance_cents {
                        ui.label(
                            loan.starting_date
                                .map(|d| d.format("%Y-%m-%d").to_string())
                                .unwrap_or_default(),
                        );
                        ui.label("Starting balance");
                        ui.label(format_money(start));
                        ui.label(format_money(start));
                        ui.label("");
                        ui.label("");
                        ui.end_row();
                    }
                });
        });
        if let Some(id) = delete {
            if let Some(l) = self.data.loan_mut(loan.id) {
                l.entries.retain(|e| e.id != id);
            }
            self.confirm_delete_entry = None;
            self.persist();
        }
    }

    fn open_entry_form(&mut self, kind: EntryKind) {
        self.entry_form = Some(EntryForm {
            kind,
            amount: String::new(),
            date: Self::today(),
            note: String::new(),
            error: None,
        });
    }

    // ---------- pop-up windows ----------

    fn entry_window(&mut self, ctx: &egui::Context) {
        let Some(form) = &mut self.entry_form else { return };
        let Some(loan_id) = self.selected else {
            self.entry_form = None;
            return;
        };
        let title = match form.kind {
            EntryKind::Payment => "Add Payment",
            EntryKind::Charge => "Add Charge",
        };
        let mut open = true;
        let mut submit = false;
        let mut cancel = false;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(match form.kind {
                    EntryKind::Payment => "Money paid toward this loan. It lowers the balance.",
                    EntryKind::Charge => "Money added to what is owed. It raises the balance.",
                });
                ui.add_space(6.0);
                egui::Grid::new("entry_form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label("Amount");
                    let r = ui.add(egui::TextEdit::singleline(&mut form.amount).hint_text("0.00"));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit = true;
                    }
                    ui.end_row();
                    ui.label("Date");
                    ui.add(egui::TextEdit::singleline(&mut form.date).hint_text("YYYY-MM-DD"));
                    ui.end_row();
                    ui.label("Note");
                    ui.add(egui::TextEdit::multiline(&mut form.note).desired_rows(2));
                    ui.end_row();
                });
                if let Some(e) = &form.error {
                    ui.colored_label(egui::Color32::from_rgb(220, 60, 60), e);
                }
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        submit = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if submit {
            let amount = parse_money(&form.amount).and_then(|a| {
                if a == 0 { Err("Amount must be more than zero.".into()) } else { Ok(a) }
            });
            match (amount, parse_date(&form.date)) {
                (Ok(a), Ok(date)) => {
                    let (kind, note) = (form.kind, form.note.clone());
                    self.data.add_entry(loan_id, kind, a, date, &note);
                    self.entry_form = None;
                    self.persist();
                    return;
                }
                (Err(e), _) | (_, Err(e)) => form.error = Some(e),
            }
        }
        if cancel || !open {
            self.entry_form = None;
        }
    }

    fn new_loan_window(&mut self, ctx: &egui::Context) {
        let Some(form) = &mut self.new_loan_form else { return };
        let people = self.data.person_names();
        let mut open = true;
        let mut submit = false;
        let mut cancel = false;
        egui::Window::new("New Loan")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("new_loan").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label("Person");
                    ui.add(egui::TextEdit::singleline(&mut form.person).hint_text("Name"));
                    ui.end_row();
                    if !people.is_empty() {
                        ui.label("");
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Existing:");
                            for p in &people {
                                if ui.small_button(p).clicked() {
                                    form.person = p.clone();
                                }
                            }
                        });
                        ui.end_row();
                    }
                    ui.label("Loan name");
                    ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("e.g. Car, Rent"));
                    ui.end_row();
                    ui.label("Who owes");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut form.direction, Direction::TheyOweMe, "They owe me");
                        ui.radio_value(&mut form.direction, Direction::IOweThem, "I owe them");
                    });
                    ui.end_row();
                });
                if let Some(e) = &form.error {
                    ui.colored_label(egui::Color32::from_rgb(220, 60, 60), e);
                }
                ui.horizontal(|ui| {
                    if ui.button("Create").clicked() {
                        submit = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if submit {
            if form.person.trim().is_empty() {
                form.error = Some("Enter the person's name.".into());
            } else {
                let (p, n, d) = (form.person.clone(), form.name.clone(), form.direction);
                let id = self.data.add_loan(&p, &n, d);
                self.new_loan_form = None;
                self.persist();
                self.select(id);
                return;
            }
        }
        if cancel || !open {
            self.new_loan_form = None;
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(form) = &mut self.settings_form else { return };
        let updater = &mut self.updater;
        let loan_id = self.selected.filter(|id| self.data.loan(*id).is_some());
        let mut open = true;
        let mut save_clicked = false;
        let mut delete = false;
        let mut cancel = false;
        let path = self.path.display().to_string();
        let size = format_size(self.file_bytes);
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if loan_id.is_some() {
                    egui::Grid::new("settings").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("Person");
                        ui.text_edit_singleline(&mut form.person);
                        ui.end_row();
                        ui.label("Loan name");
                        ui.text_edit_singleline(&mut form.name);
                        ui.end_row();
                        ui.label("Who owes");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut form.direction, Direction::TheyOweMe, "They owe me");
                            ui.radio_value(&mut form.direction, Direction::IOweThem, "I owe them");
                        });
                        ui.end_row();
                        ui.label("Starting balance");
                        ui.add(egui::TextEdit::singleline(&mut form.starting_balance).hint_text("0.00"));
                        ui.end_row();
                    });
                    ui.small("Change the starting balance here if the first one was wrong.");
                    if let Some(e) = &form.error {
                        ui.colored_label(egui::Color32::from_rgb(220, 60, 60), e);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Save changes").clicked() {
                            save_clicked = true;
                        }
                    });
                    ui.separator();
                    if form.confirm_delete {
                        ui.colored_label(
                            egui::Color32::from_rgb(220, 60, 60),
                            "Delete this loan and all its history? This can't be undone.",
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Yes, delete it").clicked() {
                                delete = true;
                            }
                            if ui.button("No").clicked() {
                                form.confirm_delete = false;
                            }
                        });
                    } else if ui.button("Delete this loan").clicked() {
                        form.confirm_delete = true;
                    }
                    ui.separator();
                }
                update_section(ui, updater);
                ui.separator();
                ui.small(format!("Data file: {path} ({size})"));
                if ui.button("Close").clicked() {
                    cancel = true;
                }
            });
        if save_clicked {
            let start = if form.starting_balance.trim().is_empty() {
                Ok(None)
            } else {
                parse_money(&form.starting_balance).map(Some)
            };
            match start {
                _ if form.person.trim().is_empty() => {
                    form.error = Some("Enter the person's name.".into());
                }
                Err(e) => form.error = Some(e),
                Ok(start) => {
                    let (p, n, d) = (form.person.trim().to_string(), form.name.trim().to_string(), form.direction);
                    if let Some(l) = loan_id.and_then(|id| self.data.loan_mut(id)) {
                        l.person = p;
                        l.name = n;
                        l.direction = d;
                        if start != l.starting_balance_cents {
                            l.starting_balance_cents = start;
                            if l.starting_date.is_none() {
                                l.starting_date = Some(Local::now().date_naive());
                            }
                        }
                    }
                    self.settings_form = None;
                    self.persist();
                    return;
                }
            }
        }
        if delete {
            self.data.loans.retain(|l| Some(l.id) != loan_id);
            self.settings_form = None;
            self.selected = None;
            self.persist();
            return;
        }
        if cancel || !open {
            self.settings_form = None;
        }
    }
}

/// The Updates part of Settings.
fn update_section(ui: &mut egui::Ui, updater: &mut Updater) {
    ui.strong("Updates");
    ui.label(format!("You have version {}", update::version()));
    let mut check = false;
    let mut install = false;
    let mut restart = false;
    match &updater.status {
        Status::Idle => check = ui.button("Check for updates").clicked(),
        Status::Checking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Checking for updates...");
            });
        }
        Status::UpToDate => {
            ui.colored_label(egui::Color32::from_rgb(60, 170, 100), "You have the newest version.");
            check = ui.button("Check again").clicked();
        }
        Status::Available(changes) => {
            ui.label("A new version is ready. What's new:");
            const SHOWN: usize = 6;
            for change in changes.iter().take(SHOWN) {
                ui.label(format!("• {change}"));
            }
            if changes.len() > SHOWN {
                ui.label(format!("and {} more", changes.len() - SHOWN));
            }
            install = ui.button("Update now").clicked();
        }
        Status::Installing => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Updating. This can take a few minutes. You can keep using the app.");
            });
            ui.add(egui::Label::new(egui::RichText::new(updater.progress()).small()).truncate());
        }
        Status::Installed => {
            ui.colored_label(egui::Color32::from_rgb(60, 170, 100), "Update installed. Restart to use it.");
            restart = ui.button("Restart now").clicked();
        }
        Status::Failed(e) => {
            ui.colored_label(egui::Color32::from_rgb(220, 60, 60), e);
            check = ui.button("Try again").clicked();
        }
    }
    if check {
        updater.check();
    }
    if install {
        updater.install();
    }
    if restart {
        match update::start_new_version() {
            Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => updater.status = Status::Failed(e),
        }
    }
}

/// "owes you $X" / "you owe $X" / "even" for a person's net total.
fn describe_net(cents: i64) -> String {
    if cents > 0 {
        format!("owes you {}", format_money(cents))
    } else if cents < 0 {
        format!("you owe {}", format_money(-cents))
    } else {
        "even".to_string()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.updater.poll() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        // While a pop-up is open, the rest of the window is greyed out so only one form is used at a time.
        let dialog_open =
            self.entry_form.is_some() || self.new_loan_form.is_some() || self.settings_form.is_some();
        if dialog_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.entry_form = None;
            self.new_loan_form = None;
            self.settings_form = None;
        }
        egui::Panel::left("accounts")
            .resizable(true)
            .default_size(280.0)
            .show(ui, |ui| ui.add_enabled_ui(!dialog_open, |ui| self.side_panel(ui)));
        egui::CentralPanel::default()
            .show(ui, |ui| ui.add_enabled_ui(!dialog_open, |ui| self.central(ui)));
        let ctx = ui.ctx().clone();
        self.entry_window(&ctx);
        self.new_loan_window(&ctx);
        self.settings_window(&ctx);
    }
}
