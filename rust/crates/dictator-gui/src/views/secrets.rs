use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, page_header, primary_button, row_divider, section_caption, section_note,
    settings_card, settings_page, settings_row,
};
use eframe::egui;

/// 1-to-1 reproduction of `secrets.loom`:
/// Encrypted XChaCha20-Poly1305 Vault (`secrets.key` mode 0600 + `secrets.json`),
/// stored secrets masked as `••••••••`, and inline Add Secret row.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let stored = state.runtime.secrets.list();

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Secrets,
            palette.amber,
            lang.t("Secrets", "Секреты"),
            lang.t(
                "API keys and tokens stored in an encrypted local vault — never exposed in chat history or logs.",
                "API-ключи и токены в локальном шифрованном хранилище — не попадают в историю чата и логи.",
            ),
        );

        section_note(
            ui,
            palette,
            lang.t(
                "Encrypted with XChaCha20-Poly1305 (256-bit key in secrets.key with 0600 permissions; secret name bound as AAD).",
                "Шифрование XChaCha20-Poly1305 (256-битный ключ в secrets.key с правами 0600; имя секрета привязано как AAD).",
            ),
        );

        section_caption(ui, palette, lang.t("Stored secrets", "Сохранённые секреты"));
        if stored.is_empty() {
            section_note(
                ui,
                palette,
                lang.t("No secrets stored yet.", "Секретов пока нет."),
            );
        }

        settings_card(ui, palette, |ui| {
            for (i, name) in stored.iter().enumerate() {
                if i > 0 {
                    row_divider(ui, palette, 52.0);
                }
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Key, palette.amber)),
                    name,
                    "••••••••••••",
                    |ui| {
                        if destructive_button(ui, palette, lang.t("Remove", "Удалить"), true)
                            .clicked()
                        {
                            let _ = state.runtime.secrets.delete(name);
                            state.show_toast(format!(
                                "{} `{name}`",
                                lang.t("Removed secret", "Удалён секрет")
                            ));
                        }
                    },
                );
            }

            if !stored.is_empty() {
                row_divider(ui, palette, 52.0);
            }

            // Inline Add row matching `secrets.loom`
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.secret_name_draft)
                                .hint_text("SECRET_NAME")
                                .desired_width(180.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut state.secret_value_draft)
                                .password(true)
                                .hint_text(lang.t("Value", "Значение"))
                                .desired_width((ui.available_width() - 96.0).max(150.0)),
                        );
                        let can_add = !state.secret_name_draft.trim().is_empty()
                            && !state.secret_value_draft.is_empty();
                        if primary_button(ui, palette, lang.t("Add", "Добавить"), can_add).clicked()
                        {
                            let name = state.secret_name_draft.trim().to_uppercase();
                            match state.runtime.secrets.set(&name, &state.secret_value_draft) {
                                Ok(()) => {
                                    state.secret_name_draft.clear();
                                    state.secret_value_draft.clear();
                                    state.show_toast(format!(
                                        "{} `{name}`",
                                        lang.t("Encrypted and saved", "Зашифровано и сохранено")
                                    ));
                                }
                                Err(err) => state.show_toast(format!("{err:#}")),
                            }
                        }
                    });
                });
        });

        section_note(
            ui,
            palette,
            &format!("Vault key: {}", state.runtime.secrets.key_path().display()),
        );
    });
}
