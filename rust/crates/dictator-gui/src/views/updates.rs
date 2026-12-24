use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    page_header, row_divider, secondary_button, section_note, settings_card, settings_page,
    settings_row, settings_switch,
};
use eframe::egui::{self, CornerRadius, FontId};

/// 1-to-1 reproduction of `updates.loom`:
/// Expandable Dictator App update card (checks GitHub Releases) +
/// Expandable Diagnostics (`doctor`) card.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Updates,
            palette.telegram,
            lang.t("Updates", "Обновления"),
            lang.t(
                "Check for new Linux & Windows releases and inspect local diagnostics.",
                "Проверка новых релизов для Linux и Windows и локальная диагностика.",
            ),
        );

        // ─── APP VERSION CARD ───
        settings_card(ui, palette, |ui| {
            settings_row(
                ui,
                palette,
                Some((IconKind::Updates, palette.telegram)),
                &format!("Dictator v{}", env!("CARGO_PKG_VERSION")),
                &state.updates_status,
                |ui| {
                    if secondary_button(
                        ui,
                        palette,
                        lang.t("Check for Updates", "Проверить обновления"),
                        true,
                    )
                    .clicked()
                    {
                        state.backend.check_updates();
                    }
                    if secondary_button(ui, palette, "GitHub", true).clicked() {
                        let _ = crate::platform::open_path_or_url(
                            "https://github.com/dr-lexus-dr/Dictator-Telegram/releases",
                        );
                    }
                },
            );
            row_divider(ui, palette, 52.0);
            let mut auto_check = state.config.ui.auto_check_updates;
            settings_row(
                ui,
                palette,
                None,
                lang.t(
                    "Check for updates automatically",
                    "Проверять обновления автоматически",
                ),
                lang.t(
                    "Checks GitHub Releases for newer Linux and Windows builds",
                    "Проверяет GitHub Releases на наличие новых сборок для Linux и Windows",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut auto_check) {
                        state.config.ui.auto_check_updates = auto_check;
                        state.save_config();
                    }
                },
            );
        });

        ui.add_space(12.0);

        // ─── DIAGNOSTICS / DOCTOR CARD ───
        settings_card(ui, palette, |ui| {
            settings_row(
                ui,
                palette,
                Some((IconKind::Sparkles, palette.violet)),
                lang.t(
                    "System Diagnostics (Doctor)",
                    "Диагностика системы (Doctor)",
                ),
                lang.t(
                    "Verify config, API keys, workspace, security policy, and local stores",
                    "Проверка конфига, ключей API, workspace, политики безопасности и хранилищ",
                ),
                |ui| {
                    if secondary_button(ui, palette, lang.t("Refresh", "Обновить"), true).clicked()
                    {
                        state.refresh_doctor();
                        state.updates_diag_open = true;
                    }
                    if secondary_button(ui, palette, lang.t("Copy", "Копировать"), true).clicked()
                    {
                        state.refresh_doctor();
                        let _ = crate::platform::copy_to_clipboard(&state.doctor_output);
                        state.show_toast(lang.t("Diagnostics copied", "Диагностика скопирована"));
                    }
                },
            );
            row_divider(ui, palette, 14.0);
            egui::Frame::new()
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    egui::Frame::new()
                        .fill(palette.surface)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&state.doctor_output)
                                        .font(FontId::monospace(11.5))
                                        .color(palette.text),
                                )
                                .selectable(true)
                                .wrap(),
                            );
                        });
                });
        });

        section_note(
            ui,
            palette,
            lang.t(
                "Cross-platform Rust port of TelegramMessenger/Dictator for Linux & Windows · MIT License.",
                "Кроссплатформенный порт TelegramMessenger/Dictator на Rust для Linux и Windows · Лицензия MIT.",
            ),
        );
    });
}
