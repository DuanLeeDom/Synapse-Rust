use std::path::PathBuf;
use std::sync::atomic::Ordering;

use eframe::egui::{
  self, Align2, CornerRadius, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use synapse_core::catalog::{self, CodecAudio, CodecVideo, Container};
use synapse_core::deps::Dependencia;
use synapse_core::download_model::{
  EscolhaFps, EscolhaNome, EscolhaResolucao, MetodoDownload, ModoConteudo, ModoQualidadeVideo,
};
use synapse_core::image_formats;
use synapse_core::version::{URL_DOCS, URL_RELEASES, VERSAO_APP};
use synapse_core::video_proc;

use crate::theme::{self, Acento, Tokens, fam_bold, fam_medium, fam_semibold};
use crate::widgets::{self, ButtonStyle, Icon, Tone};
use crate::{Aba, App, ModoVisao, SecaoPrefs};

pub fn render_top_bar(app: &mut App, ctx: &egui::Context, t: &Tokens) {
  let frame = egui::Frame::new()
    .fill(t.top_bar)
    .inner_margin(egui::Margin::symmetric(16, 0));

  egui::TopBottomPanel::top("synapse_top_bar")
    .exact_height(50.0)
    .show_separator_line(false)
    .frame(frame)
    .show(ctx, |ui| {
      ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        // Logo + Wordmark (estilo ArtCraft)
        let brand_resp = ui
          .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(tex) = &app.icone_tex {
              ui.add(egui::Image::new((tex.id(), vec2(26.0, 26.0))));
            }
            ui.label(
              egui::RichText::new("SYNAPSE")
                .font(FontId::new(15.0, fam_bold()))
                .color(t.ink_strong),
            );
            ui.label(
              egui::RichText::new(format!("v{VERSAO_APP}"))
                .font(FontId::new(11.0, fam_medium()))
                .color(t.faint),
            );
          })
          .response
          .interact(Sense::click());
        if brand_resp.clicked() {
          app.aba = Aba::Download;
        }
        if brand_resp.hovered() {
          ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        ui.add_space(10.0);

        // Barra de navegação segmentada unida com underline de 2px
        let busy_dot = app.estado.ocupado.then_some(t.accent_ink);
        let nav_items = [
          (Aba::Download, "Download", busy_dot),
          (Aba::Pipeline, "Pipeline", None),
          (Aba::Imagens, "Imagens", None),
          (Aba::Video, "Vídeo", None),
        ];
        widgets::segmented_tabs(ui, t, 32.0, &mut app.aba, &nav_items);

        // Ações à direita
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          ui.spacing_mut().item_spacing.x = 6.0;

          // Preferências
          if widgets::icon_button(
            ui,
            t,
            Icon::Settings,
            app.aba == Aba::Preferencias,
            30.0,
            "Preferências",
          )
          .clicked()
          {
            app.aba = Aba::Preferencias;
          }

          // Alternar tema Escuro / Claro
          let (theme_icon, theme_tip) = if t.dark {
            (Icon::Sun, "Mudar para tema claro")
          } else {
            (Icon::Moon, "Mudar para tema escuro")
          };
          if widgets::icon_button(ui, t, theme_icon, false, 30.0, theme_tip).clicked() {
            app.tema = app.tema.alternar();
            app.salvar_aparencia();
          }

          // Alternar Console
          if widgets::icon_button(
            ui,
            t,
            Icon::Terminal,
            app.console_aberto,
            30.0,
            "Mostrar / ocultar console",
          )
          .clicked()
          {
            app.console_aberto = !app.console_aberto;
          }

          // Indicador clicável de dependências (leva para Sobre / Diagnóstico)
          let ok = app.qtd_deps_ok();
          let total = Dependencia::TODAS.len();
          let dot_color = if app.verificando_deps {
            t.accent_ink
          } else if ok == total {
            t.good
          } else if ok > 0 {
            t.warn
          } else {
            t.bad
          };
          let label = if app.verificando_deps {
            "Verificando…".to_string()
          } else {
            format!("{ok}/{total} deps")
          };
          let font = FontId::new(12.0, fam_semibold());
          let tw = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), t.ink)
            .size()
            .x;
          let (rect, resp) = ui.allocate_exact_size(vec2(tw + 28.0, 30.0), Sense::click());
          let active = app.aba == Aba::Sobre;
          let fill = if active {
            t.segment_selected
          } else if resp.hovered() {
            t.hover
          } else {
            t.surface
          };
          let border = if active {
            t.line_strong
          } else if resp.hovered() {
            t.hover_border
          } else {
            t.line
          };
          ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
          ui.painter().rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
          );
          if active {
            widgets::paint_underline(ui.painter(), rect, t.accent);
          }
          ui.painter()
            .circle_filled(pos2(rect.left() + 10.0, rect.center().y), 3.0, dot_color);
          ui.painter().text(
            pos2(rect.left() + 19.0, rect.center().y),
            Align2::LEFT_CENTER,
            &label,
            font,
            if active || resp.hovered() {
              t.ink_strong
            } else {
              t.muted
            },
          );
          if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
          }
          if resp
            .on_hover_text("Diagnóstico de dependências e Sobre")
            .clicked()
          {
            app.aba = Aba::Sobre;
          }
        });
      });

      // Borda inferior de 1px estilo ArtCraft
      let rect = ui.max_rect();
      ui.painter().line_segment(
        [
          pos2(rect.left() - 16.0, rect.bottom()),
          pos2(rect.right() + 16.0, rect.bottom()),
        ],
        Stroke::new(1.0_f32, t.border_top_bar_edge),
      );
    });
}

pub fn render_bottom_console(app: &mut App, ctx: &egui::Context, t: &Tokens) {
  let height = if app.console_aberto { 196.0 } else { 30.0 };
  let frame = egui::Frame::new()
    .fill(t.top_bar)
    .stroke(Stroke::new(1.0_f32, t.border_top_bar_edge))
    .inner_margin(egui::Margin::symmetric(16, 0));

  egui::TopBottomPanel::bottom("synapse_console_bar")
    .exact_height(height)
    .show_separator_line(false)
    .frame(frame)
    .show(ctx, |ui| {
      // Cabeçalho / Barra de status
      ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 29.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
          let dot_color = if app.estado.ocupado {
            t.accent_ink
          } else if app.estado.ultimo_erro {
            t.bad
          } else {
            t.good
          };
          let (dot_rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
          ui.painter()
            .circle_filled(dot_rect.center(), 3.2, dot_color);

          let status = app.estado.status_texto.clone();
          ui.label(
            egui::RichText::new(status)
              .font(FontId::new(12.0, fam_medium()))
              .color(if app.estado.ultimo_erro {
                t.bad
              } else {
                t.muted
              }),
          );

          if app.estado.ocupado {
            ui.add_space(6.0);
            ui.allocate_ui(vec2(120.0, 6.0), |ui| {
              widgets::progress_bar(ui, t, app.estado.progresso, 5.0);
            });
          }

          let count = app.estado.log.lock().expect("log").len();
          ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let toggle_txt = if app.console_aberto {
              "Ocultar"
            } else {
              "Console"
            };
            if widgets::action_button(ui, t, toggle_txt, ButtonStyle::Subtle, 64.0, 22.0).clicked()
            {
              app.console_aberto = !app.console_aberto;
            }
            if app.console_aberto {
              if widgets::action_button(ui, t, "Limpar", ButtonStyle::Subtle, 52.0, 22.0).clicked()
              {
                app.estado.log.lock().expect("log").clear();
              }
              if widgets::action_button(ui, t, "Copiar", ButtonStyle::Subtle, 52.0, 22.0).clicked()
              {
                let txt = app.estado.log.lock().expect("log").join("\n");
                ui.ctx().copy_text(txt);
              }
            }
            if count > 0 {
              ui.label(
                egui::RichText::new(format!("{count} linhas"))
                  .font(FontId::new(11.0, FontFamily::Monospace))
                  .color(t.faint),
              );
            }
          });
        },
      );

      if app.console_aberto {
        widgets::divider(ui, t);
        ui.add_space(6.0);
        egui::Frame::new()
          .fill(t.sunken)
          .stroke(t.hairline())
          .corner_radius(CornerRadius::ZERO)
          .inner_margin(egui::Margin::symmetric(10, 8))
          .show(ui, |ui| {
            egui::ScrollArea::vertical()
              .id_salt("console_scroll")
              .stick_to_bottom(true)
              .max_height(140.0)
              .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let linhas = app.estado.log.lock().expect("log").clone();
                if linhas.is_empty() {
                  ui.label(
                    egui::RichText::new("Nenhuma saída registrada ainda.")
                      .font(FontId::new(11.5, FontFamily::Monospace))
                      .color(t.faint),
                  );
                } else {
                  for linha in linhas {
                    let color = if linha.starts_with("[OK]") {
                      t.good
                    } else if linha.starts_with("[ERRO]") {
                      t.bad
                    } else if linha.starts_with("[AVISO]") {
                      t.warn
                    } else if linha.starts_with("$ ") {
                      t.accent_ink
                    } else {
                      t.muted
                    };
                    ui.label(
                      egui::RichText::new(linha)
                        .font(FontId::new(11.5, FontFamily::Monospace))
                        .color(color),
                    );
                  }
                }
              });
          });
      }
    });
}

pub fn render_central(app: &mut App, ctx: &egui::Context, t: &Tokens) {
  let frame = egui::Frame::new()
    .fill(t.bg)
    .inner_margin(egui::Margin::symmetric(24, 18));

  egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
    egui::ScrollArea::vertical()
      .id_salt(("page_scroll", app.aba as u8))
      .auto_shrink([false, false])
      .show(ui, |ui| {
        if !app.aviso.is_empty() {
          widgets::banner(ui, t, &app.aviso, Tone::Bad);
          ui.add_space(12.0);
        } else if !app.sucesso.is_empty() {
          widgets::banner(ui, t, &app.sucesso, Tone::Good);
          ui.add_space(12.0);
        }

        match app.aba {
          Aba::Download => view_download(app, ui, t),
          Aba::Pipeline => view_pipeline(app, ui, t),
          Aba::Imagens => view_imagens(app, ui, t),
          Aba::Video => view_video(app, ui, t),
          Aba::Preferencias => view_preferencias(app, ui, t),
          Aba::Sobre => view_sobre(app, ui, t),
        }
        ui.add_space(12.0);
      });
  });
}

fn page_header(ui: &mut Ui, t: &Tokens, title: &str, subtitle: &str, right: impl FnOnce(&mut Ui)) {
  ui.horizontal(|ui| {
    ui.vertical(|ui| {
      ui.spacing_mut().item_spacing.y = 2.0;
      ui.label(
        egui::RichText::new(title)
          .font(FontId::new(20.0, fam_bold()))
          .color(t.ink_strong),
      );
      ui.label(
        egui::RichText::new(subtitle)
          .font(FontId::new(12.5, FontFamily::Proportional))
          .color(t.muted),
      );
    });
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
  });
  ui.add_space(14.0);
}

fn view_download(app: &mut App, ui: &mut Ui, t: &Tokens) {
  let pasta_abrir = app.download.pasta.clone();
  page_header(
    ui,
    t,
    "Download Service",
    "Cole a URL, escolha o método e o formato. O arquivo sai pronto para a timeline.",
    |ui| {
      if widgets::icon_button(ui, t, Icon::Folder, false, 30.0, "Abrir pasta de destino").clicked()
      {
        let _ = open::that(&pasta_abrir);
      }
    },
  );

  let avail = ui.available_width();
  let two_col = avail >= 740.0;
  let gap = 16.0;
  let left_w = if two_col { (avail - gap) * 0.62 } else { avail };
  let right_w = if two_col { avail - gap - left_w } else { avail };

  let draw_left = |ui: &mut Ui, app: &mut App| {
    // Card 1: Fonte & Destino
    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Fonte e destino", None);
      ui.add_space(10.0);

      widgets::hud_label(ui, t, "URL da mídia");
      ui.add_space(3.0);
      ui.horizontal(|ui| {
        let btn_w = 56.0;
        let edit_w = (ui.available_width() - btn_w - 8.0).max(160.0);
        ui.add_sized(
          [edit_w, 32.0],
          egui::TextEdit::singleline(&mut app.download.url)
            .hint_text("https://youtube.com/watch?v=... ou link de vídeo/áudio")
            .margin(egui::Margin::symmetric(10, 7)),
        );
        if widgets::action_button(ui, t, "Limpar", ButtonStyle::Secondary, btn_w, 32.0).clicked() {
          app.download.url.clear();
        }
      });

      ui.add_space(10.0);
      widgets::hud_label(ui, t, "Pasta de destino");
      ui.add_space(3.0);
      ui.horizontal(|ui| {
        let btn_w = 94.0;
        let edit_w = (ui.available_width() - btn_w - 8.0).max(160.0);
        if ui
          .add_sized(
            [edit_w, 32.0],
            egui::TextEdit::singleline(&mut app.pasta_download_text)
              .margin(egui::Margin::symmetric(10, 7)),
          )
          .changed()
        {
          app.download.pasta = PathBuf::from(&app.pasta_download_text);
        }
        if widgets::action_button(ui, t, "Procurar…", ButtonStyle::Secondary, btn_w, 32.0).clicked()
          && let Some(p) = rfd::FileDialog::new().pick_folder()
        {
          app.pasta_download_text = p.to_string_lossy().into_owned();
          app.download.pasta = p;
        }
      });

      ui.add_space(10.0);
      let nomes = vec![
        (EscolhaNome::YtDlp, "Título do site (yt-dlp)".into()),
        (EscolhaNome::Padrao, "Padrão Synapse (data/hora)".into()),
        (EscolhaNome::Definir, "Definir nome personalizado".into()),
      ];
      widgets::combo_field(
        ui,
        t,
        "dl_nome_modo",
        "Nome do arquivo",
        &mut app.download.escolha_nome,
        &nomes,
      );
      if app.download.escolha_nome == EscolhaNome::Definir {
        ui.add_space(8.0);
        widgets::hud_label(ui, t, "Nome personalizado");
        ui.add_space(3.0);
        ui.add_sized(
          [ui.available_width(), 32.0],
          egui::TextEdit::singleline(&mut app.download.nome)
            .hint_text("meu_clipe_4k")
            .margin(egui::Margin::symmetric(10, 7)),
        );
      }
    });

    ui.add_space(14.0);

    // Card 2: Método, Conteúdo e Formatos
    widgets::card(ui, t, |ui| {
      let somente_ytdlp = app.download.metodo == MetodoDownload::YtDlp;
      widgets::card_title(
        ui,
        t,
        "Método e formato",
        Some(if somente_ytdlp {
          "Escolha formatos disponíveis na origem; não há recodificação neste método."
        } else {
          "Configure o fluxo de saída e os codecs."
        }),
      );
      ui.add_space(10.0);

      widgets::hud_label(ui, t, "Método de download");
      ui.add_space(4.0);
      widgets::segmented_choice(
        ui,
        t,
        "dl_metodo",
        &mut app.download.metodo,
        &[
          (MetodoDownload::YtDlp, "Somente yt-dlp"),
          (MetodoDownload::YtDlpFfmpeg, "yt-dlp + FFmpeg"),
        ],
      );

      ui.add_space(10.0);
      widgets::hud_label(ui, t, "Conteúdo");
      ui.add_space(4.0);
      widgets::segmented_choice(
        ui,
        t,
        "dl_modo",
        &mut app.download.modo_conteudo,
        &[
          (ModoConteudo::Video, "Vídeo + Áudio"),
          (ModoConteudo::Audio, "Somente Áudio"),
        ],
      );
      app.download.harmonizar();

      if somente_ytdlp {
        ui.add_space(6.0);
        ui.label(
          egui::RichText::new(
            "Codec e resolução filtram formatos já publicados, sem recodificação. Mesclar/remuxar pode exigir FFmpeg; conversão, FPS e qualidade de saída exigem yt-dlp + FFmpeg.",
          )
          .color(t.muted),
        );
      }

      ui.add_space(12.0);
      let col_w = ((ui.available_width() - 12.0) * 0.5).max(80.0);
      ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let pode_cont = app.download.pode_escolher_container();
        let formato_audio_original = somente_ytdlp
          && app.download.modo_conteudo == ModoConteudo::Audio
          && app.download.codec_audio == CodecAudio::Original;
        ui.allocate_ui(vec2(col_w, 52.0), |ui| {
          if formato_audio_original {
            ui.vertical(|ui| {
              widgets::hud_label(ui, t, "Formato de origem");
              ui.label("Mantido como publicado");
            });
          } else {
            ui.add_enabled_ui(pode_cont, |ui| {
              let containers: Vec<(Container, String)> = app
                .download
                .containers_disponiveis()
                .into_iter()
                .map(|c| (c, catalog::container(c).rotulo.to_string()))
                .collect();
              widgets::combo_field(
                ui,
                t,
                "dl_cont",
                if somente_ytdlp {
                  "Formato/container preferido"
                } else {
                  "Container"
                },
                &mut app.download.container,
                &containers,
              );
            });
          }
        });

        let pode_vid = app.download.pode_escolher_codec_video();
        ui.allocate_ui(vec2(col_w, 52.0), |ui| {
          ui.add_enabled_ui(pode_vid, |ui| {
            let videos: Vec<(CodecVideo, String)> = app
              .download
              .codecs_video_disponiveis()
              .into_iter()
              .map(|c| (c, catalog::codec_video(c).rotulo.to_string()))
              .collect();
            widgets::combo_field(
              ui,
              t,
              "dl_cvid",
              if somente_ytdlp {
                "Preferência de vídeo"
              } else {
                "Codec de vídeo"
              },
              &mut app.download.codec_video,
              &videos,
            );
          });
        });
      });

      ui.add_space(8.0);
      ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let pode_aud = app.download.pode_escolher_codec_audio();
        ui.allocate_ui(vec2(col_w, 52.0), |ui| {
          ui.add_enabled_ui(pode_aud, |ui| {
            let audios: Vec<(CodecAudio, String)> = app
              .download
              .codecs_audio_disponiveis()
              .into_iter()
              .map(|c| (c, catalog::codec_audio(c).rotulo.to_string()))
              .collect();
            widgets::combo_field(
              ui,
              t,
              "dl_caud",
              if somente_ytdlp {
                "Preferência de áudio"
              } else {
                "Codec de áudio"
              },
              &mut app.download.codec_audio,
              &audios,
            );
          });
        });

        let pode_res = app.download.modo_conteudo == ModoConteudo::Video;
        ui.allocate_ui(vec2(col_w, 52.0), |ui| {
          ui.add_enabled_ui(pode_res, |ui| {
            let res = vec![
              (EscolhaResolucao::Original, "Original".into()),
              (EscolhaResolucao::Predefinida, "Predefinida".into()),
              (EscolhaResolucao::Personalizada, "Personalizada".into()),
            ];
            widgets::combo_field(
              ui,
              t,
              "dl_res",
              "Resolução",
              &mut app.download.resolucao,
              &res,
            );
          });
        });
      });

      if app.download.modo_conteudo == ModoConteudo::Video {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
          ui.spacing_mut().item_spacing.x = 12.0;
          ui.allocate_ui(vec2(col_w, 52.0), |ui| {
            if app.download.resolucao == EscolhaResolucao::Predefinida {
              let resolucoes: Vec<(i32, String)> = catalog::RESOLUCOES
                .iter()
                .enumerate()
                .map(|(i, r)| (i as i32, r.rotulo.to_string()))
                .collect();
              widgets::combo_field(
                ui,
                t,
                "dl_altura",
                "Altura",
                &mut app.download.indice_res,
                &resolucoes,
              );
            } else if app.download.resolucao == EscolhaResolucao::Personalizada {
              ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                widgets::hud_label(ui, t, "Dimensões (L × A)");
                ui.horizontal(|ui| {
                  ui.add(
                    egui::DragValue::new(&mut app.download.largura)
                      .range(0..=7680)
                      .suffix("px"),
                  );
                  ui.label("×");
                  ui.add(
                    egui::DragValue::new(&mut app.download.altura)
                      .range(0..=4320)
                      .suffix("px"),
                  );
                });
              });
            }
          });

          let pode_fps = app.download.pode_escolher_fps();
          ui.allocate_ui(vec2(col_w, 52.0), |ui| {
            ui.add_enabled_ui(pode_fps, |ui| {
              let fps = vec![
                (EscolhaFps::Original, "Original".into()),
                (EscolhaFps::Personalizado, "Personalizado".into()),
              ];
              widgets::combo_field(ui, t, "dl_fps", "FPS", &mut app.download.fps, &fps);
            });
          });
        });

        if app.download.fps == EscolhaFps::Personalizado && app.download.pode_escolher_fps() {
          ui.add_space(6.0);
          let opcoes: Vec<(i32, String)> = synapse_core::download_model::FPS_VALIDOS
            .iter()
            .map(|&f| (f, format!("{f} fps")))
            .collect();
          widgets::combo_field(
            ui,
            t,
            "dl_fps_val",
            "Taxa de quadros",
            &mut app.download.fps_valor,
            &opcoes,
          );
        }
      }
    });

    // Card 3: Qualidade (apenas quando aplicável)
    let faixa_v = catalog::faixa_video(app.download.codec_video);
    let faixa_a = catalog::faixa_audio(app.download.codec_audio);
    let aceita_br = catalog::codec_video(app.download.codec_video).aceita_taxa_bits;
    if app.download.metodo == MetodoDownload::YtDlpFfmpeg
      && ((faixa_v.is_some() && app.download.modo_conteudo == ModoConteudo::Video)
        || faixa_a.is_some()
        || aceita_br)
    {
      ui.add_space(14.0);
      widgets::card(ui, t, |ui| {
        widgets::card_title(ui, t, "Qualidade e taxa de bits", None);
        ui.add_space(10.0);

        if aceita_br && app.download.modo_conteudo == ModoConteudo::Video {
          widgets::hud_label(ui, t, "Modo de controle");
          ui.add_space(4.0);
          widgets::segmented_choice(
            ui,
            t,
            "dl_modo_q",
            &mut app.download.modo_qualidade_video,
            &[
              (ModoQualidadeVideo::Qualidade, "Qualidade (CRF/q)"),
              (ModoQualidadeVideo::TaxaBits, "Taxa de bits (kbps)"),
            ],
          );
          ui.add_space(10.0);
        }

        if app.download.modo_conteudo == ModoConteudo::Video {
          if aceita_br && app.download.modo_qualidade_video == ModoQualidadeVideo::TaxaBits {
            ui.horizontal(|ui| {
              widgets::hud_label(ui, t, "Taxa de bits (vídeo)");
              ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                  egui::RichText::new(format!("{} kbps", app.download.taxa_bits_video))
                    .font(FontId::new(12.0, FontFamily::Monospace))
                    .color(t.accent_ink),
                );
              });
            });
            ui.add(
              egui::Slider::new(&mut app.download.taxa_bits_video, 100..=20000).show_value(false),
            );
          } else if let Some((min, max, _)) = faixa_v {
            ui.horizontal(|ui| {
              widgets::hud_label(ui, t, "Qualidade de vídeo");
              ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                  egui::RichText::new(format!("{}", app.download.qualidade_video))
                    .font(FontId::new(12.0, FontFamily::Monospace))
                    .color(t.accent_ink),
                );
              });
            });
            ui.add(
              egui::Slider::new(&mut app.download.qualidade_video, min..=max).show_value(false),
            );
          }
          ui.add_space(6.0);
        }

        if let Some((min, max, _)) = faixa_a {
          ui.horizontal(|ui| {
            widgets::hud_label(ui, t, "Qualidade de áudio");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
              ui.label(
                egui::RichText::new(format!("{}", app.download.qualidade_audio))
                  .font(FontId::new(12.0, FontFamily::Monospace))
                  .color(t.accent_ink),
              );
            });
          });
          ui.add(egui::Slider::new(&mut app.download.qualidade_audio, min..=max).show_value(false));
        }
      });
    }
  };

  let draw_right = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      ui.horizontal(|ui| {
        widgets::card_title(ui, t, "Resumo da saída", None);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          if app.estado.ocupado {
            widgets::status_pill(ui, t, "EXECUTANDO", Tone::Accent);
          } else {
            widgets::status_pill(ui, t, "PRONTO", Tone::Good);
          }
        });
      });
      ui.add_space(12.0);

      let metodo_str = match app.download.metodo {
        MetodoDownload::YtDlp => "Somente yt-dlp",
        MetodoDownload::YtDlpFfmpeg => "yt-dlp + FFmpeg",
      };
      let formato_audio_original = app.download.metodo == MetodoDownload::YtDlp
        && app.download.modo_conteudo == ModoConteudo::Audio
        && app.download.codec_audio == CodecAudio::Original;
      let cont_str = if formato_audio_original {
        "Original da fonte"
      } else {
        catalog::container(app.download.container).rotulo
      };
      let video_label = if app.download.metodo == MetodoDownload::YtDlp
        && app.download.modo_conteudo == ModoConteudo::Video
      {
        "Vídeo (origem)"
      } else {
        "Vídeo"
      };
      let audio_label = if app.download.metodo == MetodoDownload::YtDlp {
        "Áudio (origem)"
      } else {
        "Áudio"
      };
      let vid_str = if app.download.modo_conteudo == ModoConteudo::Audio {
        "Desativado"
      } else {
        catalog::codec_video(app.download.codec_video).rotulo
      };
      let aud_str = catalog::codec_audio(app.download.codec_audio).rotulo;
      let res_str = match app.download.resolucao {
        EscolhaResolucao::Original => "Original".into(),
        EscolhaResolucao::Predefinida => catalog::RESOLUCOES
          .get(app.download.indice_res as usize)
          .map(|r| r.rotulo.to_string())
          .unwrap_or_else(|| "Predefinida".into()),
        EscolhaResolucao::Personalizada => {
          format!("{}×{}", app.download.largura, app.download.altura)
        }
      };
      let fps_str = match app.download.fps {
        EscolhaFps::Original => "Original".into(),
        EscolhaFps::Personalizado => format!("{} fps", app.download.fps_valor),
      };
      let cookies_str = if app.cfg.usando_cookies() {
        "Ativo"
      } else {
        "Desativado"
      };

      widgets::kv_row(ui, t, "Método", metodo_str, false);
      ui.add_space(6.0);
      widgets::kv_row(
        ui,
        t,
        if formato_audio_original {
          "Formato da fonte"
        } else {
          "Container"
        },
        cont_str,
        true,
      );
      ui.add_space(6.0);
      widgets::kv_row(ui, t, video_label, vid_str, false);
      ui.add_space(6.0);
      widgets::kv_row(ui, t, audio_label, aud_str, false);
      ui.add_space(6.0);
      widgets::kv_row(ui, t, "Resolução", &res_str, false);
      ui.add_space(6.0);
      widgets::kv_row(ui, t, "FPS", &fps_str, false);
      ui.add_space(6.0);
      widgets::kv_row(ui, t, "Cookies", cookies_str, app.cfg.usando_cookies());

      ui.add_space(16.0);

      if let Some(id) = app.fila.editando {
        widgets::status_pill(ui, t, &format!("EDITANDO ITEM #{id}"), Tone::Accent);
        ui.add_space(6.0);
        if widgets::full_button(
          ui,
          t,
          "Salvar alterações do item",
          ButtonStyle::Primary,
          38.0,
        )
        .clicked()
        {
          app.salvar_edicao_fila();
        }
        ui.add_space(6.0);
        if widgets::full_button(ui, t, "Cancelar edição", ButtonStyle::Secondary, 32.0).clicked()
        {
          app.cancelar_edicao_fila();
        }
      } else {
        if !app.download.url.trim().is_empty() {
          ui.label(crate::queue::dominio(&app.download.url));
          ui.add_space(6.0);
        }
        let url_preenchida = !app.download.url.trim().is_empty();
        if ui
          .add_enabled_ui(url_preenchida, |ui| {
            widgets::full_button(ui, t, "Adicionar à fila", ButtonStyle::Primary, 38.0).clicked()
          })
          .inner
        {
          app.adicionar_a_fila();
        }
      }

      if app.estado.ocupado {
        ui.add_space(8.0);
        if widgets::full_button(ui, t, "Cancelar tarefa", ButtonStyle::Danger, 32.0).clicked() {
          app.estado.cancelar.store(true, Ordering::Relaxed);
        }
        ui.add_space(10.0);
        widgets::progress_bar(ui, t, app.estado.progresso, 6.0);
      }
    });

    ui.add_space(14.0);

    // Card de status das ferramentas usadas nesta aba
    widgets::card_compact(ui, t, t.sunken, |ui| {
      widgets::hud_label(ui, t, "Ferramentas utilizadas");
      ui.add_space(8.0);
      ui.horizontal(|ui| {
        let yt_ok = app.dep_localizada(Dependencia::YtDlp);
        widgets::status_pill(
          ui,
          t,
          if yt_ok { "yt-dlp OK" } else { "yt-dlp FALTA" },
          if yt_ok { Tone::Good } else { Tone::Bad },
        );
        if app.download.exige_ffmpeg() {
          let ff_ok = app.dep_localizada(Dependencia::Ffmpeg);
          widgets::status_pill(
            ui,
            t,
            if ff_ok { "FFmpeg OK" } else { "FFmpeg FALTA" },
            if ff_ok { Tone::Good } else { Tone::Bad },
          );
        }
      });
    });
  };

  if two_col {
    ui.horizontal_top(|ui| {
      ui.spacing_mut().item_spacing.x = gap;
      ui.allocate_ui_with_layout(
        vec2(left_w.max(200.0), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(left_w.max(200.0));
          draw_left(ui, app);
        },
      );
      ui.allocate_ui_with_layout(
        vec2(right_w.max(180.0), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(right_w.max(180.0));
          draw_right(ui, app);
        },
      );
    });
  } else {
    draw_left(ui, app);
    ui.add_space(14.0);
    draw_right(ui, app);
  }
  ui.add_space(14.0);
  crate::queue::painel(app, ui, t);
}

fn view_pipeline(app: &mut App, ui: &mut Ui, t: &Tokens) {
  page_header(
    ui,
    t,
    "Media Pipeline",
    "Perfis e parâmetros FFmpeg exatos otimizados para cada editor não linear.",
    |ui| {
      ui.spacing_mut().item_spacing.x = 6.0;
      if widgets::icon_button(
        ui,
        t,
        Icon::List,
        app.modo_pipeline == ModoVisao::Lista,
        30.0,
        "Visualização em lista",
      )
      .clicked()
      {
        app.modo_pipeline = ModoVisao::Lista;
      }
      if widgets::icon_button(
        ui,
        t,
        Icon::Grid,
        app.modo_pipeline == ModoVisao::Grade,
        30.0,
        "Visualização em grade",
      )
      .clicked()
      {
        app.modo_pipeline = ModoVisao::Grade;
      }
      ui.add_space(4.0);
      ui.add_sized(
        [220.0, 30.0],
        egui::TextEdit::singleline(&mut app.busca_pipeline)
          .hint_text("Buscar editor ou alias…")
          .margin(egui::Margin::symmetric(10, 6)),
      );
    },
  );

  let perfis = video_proc::perfis();
  let query = app.busca_pipeline.trim().to_ascii_lowercase();
  let filtrados: Vec<(usize, &video_proc::PerfilEdicao)> = perfis
    .iter()
    .enumerate()
    .filter(|(_, p)| {
      query.is_empty()
        || p.nome.to_ascii_lowercase().contains(&query)
        || p.alias.to_ascii_lowercase().contains(&query)
        || p.obs.to_ascii_lowercase().contains(&query)
    })
    .collect();

  ui.horizontal(|ui| {
    widgets::hud_label(
      ui,
      t,
      &format!("Editores disponíveis ({})", filtrados.len()),
    );
  });
  ui.add_space(6.0);

  if app.modo_pipeline == ModoVisao::Grade {
    let avail = ui.available_width();
    let cols = if avail >= 960.0 {
      3
    } else if avail >= 620.0 {
      2
    } else {
      1
    };
    let gap = 12.0;
    let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32)
      .floor()
      .max(220.0);

    for row in filtrados.chunks(cols) {
      ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for &(idx, p) in row {
          let selected = app.perfil_editor == idx;
          let (rect, resp) = ui.allocate_exact_size(vec2(card_w, 96.0), Sense::click());
          if resp.clicked() {
            app.perfil_editor = idx;
            app.formato_perfil = 0;
          }
          let fill = if selected {
            t.selected
          } else if resp.hovered() {
            t.hover
          } else {
            t.surface
          };
          let border = if selected {
            t.accent
          } else if resp.hovered() {
            t.hover_border
          } else {
            t.line
          };
          ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
          ui.painter().rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
          );
          if selected {
            widgets::paint_underline(ui.painter(), rect, t.accent);
          }

          let inner = rect.shrink(14.0);
          ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.horizontal(|ui| {
              widgets::editor_monogram(ui, t, p.nome, idx, 42.0);
              ui.add_space(4.0);
              ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                  ui.label(
                    egui::RichText::new(p.nome)
                      .font(FontId::new(13.5, fam_bold()))
                      .color(t.ink_strong),
                  );
                });
                ui.label(
                  egui::RichText::new(p.alias)
                    .font(FontId::new(11.5, fam_medium()))
                    .color(if selected { t.accent_ink } else { t.muted }),
                );
              });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
              ui.label(
                egui::RichText::new(format!("{} formatos", p.formatos.len()))
                  .font(FontId::new(11.0, FontFamily::Monospace))
                  .color(t.faint),
              );
              if p.is_studio {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                  ui.label(
                    egui::RichText::new("STUDIO")
                      .font(FontId::new(10.0, fam_semibold()))
                      .color(t.accent_ink),
                  );
                });
              }
            });
          });
          if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
          }
        }
      });
      ui.add_space(10.0);
    }
  } else {
    // List view estilo craft-list-light.png
    egui::Frame::new()
      .fill(t.surface)
      .stroke(t.hairline())
      .corner_radius(CornerRadius::ZERO)
      .show(ui, |ui| {
        // Cabeçalho da tabela
        egui::Frame::new()
          .fill(t.table_header)
          .inner_margin(egui::Margin::symmetric(14, 8))
          .show(ui, |ui| {
            ui.horizontal(|ui| {
              ui.allocate_ui(vec2(220.0, 16.0), |ui| widgets::hud_label(ui, t, "Editor"));
              ui.allocate_ui(vec2(140.0, 16.0), |ui| widgets::hud_label(ui, t, "Alias"));
              ui.allocate_ui(vec2(90.0, 16.0), |ui| widgets::hud_label(ui, t, "Formatos"));
              ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::hud_label(ui, t, "Ação");
              });
            });
          });
        widgets::divider(ui, t);

        for &(idx, p) in &filtrados {
          let selected = app.perfil_editor == idx;
          let fill = if selected { t.selected } else { t.surface };
          egui::Frame::new()
            .fill(fill)
            .inner_margin(egui::Margin::symmetric(14, 8))
            .show(ui, |ui| {
              ui.horizontal(|ui| {
                ui.allocate_ui(vec2(220.0, 28.0), |ui| {
                  ui.horizontal(|ui| {
                    widgets::editor_monogram(ui, t, p.nome, idx, 26.0);
                    ui.label(
                      egui::RichText::new(p.nome)
                        .font(FontId::new(13.0, fam_semibold()))
                        .color(t.ink_strong),
                    );
                  });
                });
                ui.allocate_ui(vec2(140.0, 28.0), |ui| {
                  ui.label(
                    egui::RichText::new(p.alias)
                      .font(FontId::new(12.0, FontFamily::Proportional))
                      .color(t.muted),
                  );
                });
                ui.allocate_ui(vec2(90.0, 28.0), |ui| {
                  ui.label(
                    egui::RichText::new(format!("{}", p.formatos.len()))
                      .font(FontId::new(12.0, FontFamily::Monospace))
                      .color(t.accent_ink),
                  );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                  let lbl = if selected {
                    "Selecionado"
                  } else {
                    "Inspecionar"
                  };
                  let st = if selected {
                    ButtonStyle::AccentOutline
                  } else {
                    ButtonStyle::Secondary
                  };
                  if widgets::action_button(ui, t, lbl, st, 92.0, 26.0).clicked() {
                    app.perfil_editor = idx;
                    app.formato_perfil = 0;
                  }
                });
              });
            });
          let y = ui.cursor().top();
          ui.painter().line_segment(
            [
              pos2(ui.min_rect().left(), y),
              pos2(ui.max_rect().right(), y),
            ],
            Stroke::new(1.0_f32, t.table_divider),
          );
        }
      });
  }

  ui.add_space(16.0);

  // Inspetor de formatos e parâmetros FFmpeg do editor selecionado
  let p = &perfis[app.perfil_editor.min(perfis.len() - 1)];
  widgets::card(ui, t, |ui| {
    ui.horizontal(|ui| {
      widgets::editor_monogram(ui, t, p.nome, app.perfil_editor, 36.0);
      ui.add_space(4.0);
      ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.label(
          egui::RichText::new(format!("{} — {}", p.nome, p.alias))
            .font(FontId::new(15.0, fam_bold()))
            .color(t.ink_strong),
        );
        ui.label(
          egui::RichText::new(p.obs)
            .font(FontId::new(12.0, FontFamily::Proportional))
            .color(t.muted),
        );
      });
    });

    ui.add_space(12.0);
    let formatos: Vec<(usize, String)> = p
      .formatos
      .iter()
      .enumerate()
      .map(|(i, f)| (i, f.caption.to_string()))
      .collect();
    widgets::combo_field(
      ui,
      t,
      "pipe_fmt",
      "Formato do perfil",
      &mut app.formato_perfil,
      &formatos,
    );

    let f = &p.formatos[app.formato_perfil.min(p.formatos.len() - 1)];
    ui.add_space(12.0);

    ui.horizontal(|ui| {
      widgets::status_pill(ui, t, &format!("EXT: .{}", f.ext), Tone::Accent);
      widgets::status_pill(ui, t, &format!("MERGE: {}", f.merge_format), Tone::Neutral);
      if f.somente_audio {
        widgets::status_pill(ui, t, "SOMENTE ÁUDIO", Tone::Warn);
      }
    });

    ui.add_space(10.0);
    widgets::hud_label(ui, t, "Parâmetros de vídeo FFmpeg");
    ui.add_space(4.0);
    widgets::card_compact(ui, t, t.sunken, |ui| {
      ui.horizontal(|ui| {
        ui.label(
          egui::RichText::new(f.video_params)
            .font(FontId::new(12.0, FontFamily::Monospace))
            .color(t.ink),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          if widgets::icon_button(ui, t, Icon::Copy, false, 26.0, "Copiar parâmetros FFmpeg")
            .clicked()
          {
            ui.ctx().copy_text(f.video_params.to_string());
          }
        });
      });
    });

    ui.add_space(12.0);
    widgets::hud_label(
      ui,
      t,
      &format!("Opções de áudio disponíveis ({})", f.audios.len()),
    );
    ui.add_space(4.0);
    egui::Frame::new()
      .fill(t.sunken)
      .stroke(t.hairline())
      .corner_radius(CornerRadius::ZERO)
      .show(ui, |ui| {
        for (i, a) in f.audios.iter().enumerate() {
          if i > 0 {
            widgets::divider(ui, t);
          }
          egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(12, 7))
            .show(ui, |ui| {
              ui.horizontal(|ui| {
                ui.label(
                  egui::RichText::new(a.caption)
                    .font(FontId::new(12.5, fam_medium()))
                    .color(t.ink_strong),
                );
                ui.add_space(8.0);
                ui.label(
                  egui::RichText::new(a.params)
                    .font(FontId::new(11.5, FontFamily::Monospace))
                    .color(t.accent_ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                  if widgets::action_button(ui, t, "Copiar", ButtonStyle::Subtle, 56.0, 22.0)
                    .clicked()
                  {
                    ui.ctx().copy_text(a.params.to_string());
                  }
                });
              });
            });
        }
      });
  });
}

fn view_imagens(app: &mut App, ui: &mut Ui, t: &Tokens) {
  page_header(
    ui,
    t,
    "Image Processor",
    "Conversão em lote via ImageMagick com 142 formatos de saída e suporte a arrastar e soltar.",
    |ui| {
      ui.spacing_mut().item_spacing.x = 8.0;
      if widgets::icon_button(ui, t, Icon::Trash, false, 30.0, "Limpar lista").clicked() {
        app.caminhos_imagem.clear();
      }
      if widgets::action_button(
        ui,
        t,
        "+ Adicionar arquivos…",
        ButtonStyle::Primary,
        148.0,
        30.0,
      )
      .clicked()
        && let Some(lista) = rfd::FileDialog::new().pick_files()
      {
        app.caminhos_imagem.extend(lista);
      }
    },
  );

  let avail = ui.available_width();
  let two_col = avail >= 760.0;
  let gap = 16.0;
  let left_w = if two_col { (avail - gap) * 0.56 } else { avail };
  let right_w = if two_col { avail - gap - left_w } else { avail };

  let draw_left = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      ui.horizontal(|ui| {
        widgets::card_title(ui, t, "Fila de arquivos", None);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          widgets::status_pill(
            ui,
            t,
            &format!("{} ARQUIVO(S)", app.caminhos_imagem.len()),
            if app.caminhos_imagem.is_empty() {
              Tone::Neutral
            } else {
              Tone::Accent
            },
          );
        });
      });
      ui.add_space(10.0);

      if app.caminhos_imagem.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
        ui.painter().rect_stroke(
          rect,
          CornerRadius::ZERO,
          Stroke::new(1.0_f32, t.line_strong),
          StrokeKind::Inside,
        );
        let icon_rect = Rect::from_center_size(
          pos2(rect.center().x, rect.center().y - 30.0),
          vec2(38.0, 38.0),
        );
        widgets::paint_icon(ui.painter(), icon_rect, Icon::Image, t.faint);
        ui.painter().text(
          pos2(rect.center().x, rect.center().y + 10.0),
          Align2::CENTER_CENTER,
          "Arraste imagens para esta janela",
          FontId::new(13.5, fam_semibold()),
          t.ink,
        );
        ui.painter().text(
          pos2(rect.center().x, rect.center().y + 30.0),
          Align2::CENTER_CENTER,
          "ou clique em “+ Adicionar arquivos…” para montar o lote.",
          FontId::new(12.0, FontFamily::Proportional),
          t.muted,
        );
      } else {
        let mut remover: Option<usize> = None;
        egui::Frame::new()
          .fill(t.sunken)
          .stroke(t.hairline())
          .corner_radius(CornerRadius::ZERO)
          .show(ui, |ui| {
            egui::ScrollArea::vertical()
              .id_salt("img_queue_scroll")
              .max_height(320.0)
              .show(ui, |ui| {
                for (i, path) in app.caminhos_imagem.iter().enumerate() {
                  if i > 0 {
                    widgets::divider(ui, t);
                  }
                  let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("arquivo");
                  let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_uppercase();
                  egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                      ui.horizontal(|ui| {
                        widgets::status_pill(
                          ui,
                          t,
                          if ext.is_empty() { "IMG" } else { &ext },
                          Tone::Neutral,
                        );
                        ui.label(
                          egui::RichText::new(name)
                            .font(FontId::new(12.5, fam_medium()))
                            .color(t.ink_strong),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                          if widgets::icon_button(
                            ui,
                            t,
                            Icon::Close,
                            false,
                            22.0,
                            "Remover da fila",
                          )
                          .clicked()
                          {
                            remover = Some(i);
                          }
                        });
                      });
                    });
                }
              });
          });
        if let Some(i) = remover {
          app.caminhos_imagem.remove(i);
        }
      }
    });
  };

  let draw_right = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Formato de saída", None);
      ui.add_space(8.0);
      ui.add_sized(
        [ui.available_width(), 30.0],
        egui::TextEdit::singleline(&mut app.busca_imagem_formato)
          .hint_text("Filtrar entre 142 formatos… (ex: webp, avif, tiff)")
          .margin(egui::Margin::symmetric(10, 6)),
      );
      ui.add_space(8.0);

      let q = app.busca_imagem_formato.trim().to_ascii_lowercase();
      let itens: Vec<(String, String)> = image_formats::CATALOGO
        .iter()
        .filter(|f| {
          q.is_empty()
            || f.chave.to_ascii_lowercase().contains(&q)
            || f.rotulo.to_ascii_lowercase().contains(&q)
            || f.observacao.to_ascii_lowercase().contains(&q)
            || f.grupo.to_ascii_lowercase().contains(&q)
        })
        .map(|f| (f.chave.to_string(), format!("{} · {}", f.rotulo, f.grupo)))
        .collect();
      widgets::combo_field(
        ui,
        t,
        "img_fmt_combo",
        "Formato",
        &mut app.formato_imagem,
        &itens,
      );

      let info = image_formats::info(&app.formato_imagem);
      ui.add_space(6.0);
      ui.horizontal(|ui| {
        widgets::status_pill(ui, t, info.grupo, Tone::Accent);
      });
      ui.add_space(4.0);
      ui.label(
        egui::RichText::new(info.observacao)
          .font(FontId::new(12.0, FontFamily::Proportional))
          .color(t.muted),
      );
    });

    ui.add_space(14.0);

    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Ajustes de conversão", None);
      ui.add_space(10.0);

      ui.horizontal(|ui| {
        widgets::hud_label(ui, t, "Qualidade");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          let txt = if app.imagem.qualidade < 0 {
            "Padrão".into()
          } else {
            format!("{}%", app.imagem.qualidade)
          };
          ui.label(
            egui::RichText::new(txt)
              .font(FontId::new(12.0, FontFamily::Monospace))
              .color(t.accent_ink),
          );
        });
      });
      ui.add(egui::Slider::new(&mut app.imagem.qualidade, -1..=100).show_value(false));

      ui.add_space(8.0);
      ui.horizontal(|ui| {
        widgets::hud_label(ui, t, "Compressão");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          let txt = if app.imagem.compressao < 0 {
            "Padrão".into()
          } else {
            format!("Nível {}", app.imagem.compressao)
          };
          ui.label(
            egui::RichText::new(txt)
              .font(FontId::new(12.0, FontFamily::Monospace))
              .color(t.accent_ink),
          );
        });
      });
      ui.add(egui::Slider::new(&mut app.imagem.compressao, -1..=9).show_value(false));

      ui.add_space(10.0);
      widgets::divider(ui, t);
      ui.add_space(10.0);

      widgets::toggle_switch(ui, t, &mut app.imagem.redimensionar, "Redimensionar saída");
      if app.imagem.redimensionar {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
          ui.label(egui::RichText::new("L:").color(t.muted));
          ui.add(
            egui::DragValue::new(&mut app.imagem.largura)
              .range(0..=16384)
              .suffix("px"),
          );
          ui.label(egui::RichText::new("A:").color(t.muted));
          ui.add(
            egui::DragValue::new(&mut app.imagem.altura)
              .range(0..=16384)
              .suffix("px"),
          );
        });
        widgets::toggle_switch(ui, t, &mut app.imagem.manter_proporcao, "Manter proporção");
      }
      ui.add_space(4.0);
      widgets::toggle_switch(
        ui,
        t,
        &mut app.imagem.remover_metadados,
        "Remover metadados (-strip)",
      );
      ui.add_space(4.0);
      widgets::toggle_switch(
        ui,
        t,
        &mut app.imagem.sem_perda,
        "Modo sem perda (quando suportado)",
      );

      ui.add_space(14.0);
      let pode = !app.estado.ocupado && !app.caminhos_imagem.is_empty();
      ui.add_enabled_ui(pode, |ui| {
        if widgets::full_button(ui, t, "Processar imagens", ButtonStyle::Primary, 38.0).clicked() {
          app.iniciar_imagens();
        }
      });
      if app.estado.ocupado {
        ui.add_space(8.0);
        if widgets::full_button(ui, t, "Cancelar", ButtonStyle::Danger, 32.0).clicked() {
          app.estado.cancelar.store(true, Ordering::Relaxed);
        }
      }
    });

    ui.add_space(12.0);
    widgets::card_compact(ui, t, t.sunken, |ui| {
      ui.horizontal(|ui| {
        widgets::hud_label(ui, t, "Dependência");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          let ok = app.dep_localizada(Dependencia::ImageMagick);
          widgets::status_pill(
            ui,
            t,
            if ok {
              "ImageMagick OK"
            } else {
              "ImageMagick FALTA"
            },
            if ok { Tone::Good } else { Tone::Bad },
          );
        });
      });
    });
  };

  if two_col {
    ui.horizontal_top(|ui| {
      ui.spacing_mut().item_spacing.x = gap;
      ui.allocate_ui_with_layout(
        vec2(left_w.max(200.0), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(left_w.max(200.0));
          draw_left(ui, app);
        },
      );
      ui.allocate_ui_with_layout(
        vec2(right_w.max(180.0), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(right_w.max(180.0));
          draw_right(ui, app);
        },
      );
    });
  } else {
    draw_left(ui, app);
    ui.add_space(14.0);
    draw_right(ui, app);
  }
}

fn view_video(app: &mut App, ui: &mut Ui, t: &Tokens) {
  page_header(
    ui,
    t,
    "Video Processor",
    "Conversão local de vídeo e áudio via FFmpeg com controle direto de codecs.",
    |ui| {
      if widgets::action_button(
        ui,
        t,
        "Escolher arquivo…",
        ButtonStyle::Primary,
        140.0,
        30.0,
      )
      .clicked()
        && let Some(p) = rfd::FileDialog::new().pick_file()
      {
        app.arquivo_video = p;
      }
    },
  );

  let avail = ui.available_width();
  let two_col = avail >= 740.0;
  let gap = 16.0;
  let left_w = if two_col { (avail - gap) * 0.62 } else { avail };
  let right_w = if two_col { avail - gap - left_w } else { avail };

  let draw_left = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Arquivo de entrada", None);
      ui.add_space(10.0);

      if app.arquivo_video.as_os_str().is_empty() {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::click());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
        ui.painter().rect_stroke(
          rect,
          CornerRadius::ZERO,
          Stroke::new(
            1.0_f32,
            if resp.hovered() {
              t.accent
            } else {
              t.line_strong
            },
          ),
          StrokeKind::Inside,
        );
        let ir =
          Rect::from_center_size(pos2(rect.left() + 36.0, rect.center().y), vec2(30.0, 30.0));
        widgets::paint_icon(ui.painter(), ir, Icon::Video, t.faint);
        ui.painter().text(
          pos2(rect.left() + 66.0, rect.center().y - 9.0),
          Align2::LEFT_CENTER,
          "Clique ou arraste um arquivo de vídeo/áudio",
          FontId::new(13.0, fam_semibold()),
          t.ink,
        );
        ui.painter().text(
          pos2(rect.left() + 66.0, rect.center().y + 11.0),
          Align2::LEFT_CENTER,
          "MP4, MKV, MOV, WEBM, AVI, WAV, FLAC e mais.",
          FontId::new(11.5, FontFamily::Proportional),
          t.muted,
        );
        if resp.clicked()
          && let Some(p) = rfd::FileDialog::new().pick_file()
        {
          app.arquivo_video = p;
        }
        if resp.hovered() {
          ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
      } else {
        widgets::card_compact(ui, t, t.sunken, |ui| {
          ui.horizontal(|ui| {
            let ext = app
              .arquivo_video
              .extension()
              .and_then(|e| e.to_str())
              .unwrap_or("VID")
              .to_uppercase();
            widgets::status_pill(ui, t, &ext, Tone::Accent);
            ui.vertical(|ui| {
              ui.spacing_mut().item_spacing.y = 1.0;
              let name = app
                .arquivo_video
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
              ui.label(
                egui::RichText::new(name)
                  .font(FontId::new(13.0, fam_semibold()))
                  .color(t.ink_strong),
              );
              ui.label(
                egui::RichText::new(app.arquivo_video.display().to_string())
                  .font(FontId::new(11.0, FontFamily::Monospace))
                  .color(t.faint),
              );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
              if widgets::icon_button(ui, t, Icon::Close, false, 24.0, "Remover arquivo").clicked()
              {
                app.arquivo_video.clear();
              }
            });
          });
        });
      }
    });

    ui.add_space(14.0);

    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Parâmetros de codificação", None);
      ui.add_space(10.0);

      let containers: Vec<(Container, String)> = (0..=4)
        .filter_map(Container::from_index)
        .map(|c| (c, catalog::container(c).rotulo.to_string()))
        .collect();
      widgets::combo_field(
        ui,
        t,
        "vid_cont",
        "Container",
        &mut app.video.container,
        &containers,
      );

      ui.add_space(8.0);
      let col_w = ((ui.available_width() - 12.0) * 0.5).max(80.0);
      ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.allocate_ui(vec2(col_w, 52.0), |ui| {
          ui.add_enabled_ui(!app.video.somente_audio, |ui| {
            let videos: Vec<(CodecVideo, String)> = (0..=7)
              .filter_map(CodecVideo::from_index)
              .map(|c| (c, catalog::codec_video(c).rotulo.to_string()))
              .collect();
            widgets::combo_field(
              ui,
              t,
              "vid_cv",
              "Codec de vídeo",
              &mut app.video.codec_video,
              &videos,
            );
          });
        });
        ui.allocate_ui(vec2(col_w, 52.0), |ui| {
          let audios: Vec<(CodecAudio, String)> = (0..=7)
            .filter_map(CodecAudio::from_index)
            .map(|c| (c, catalog::codec_audio(c).rotulo.to_string()))
            .collect();
          widgets::combo_field(
            ui,
            t,
            "vid_ca",
            "Codec de áudio",
            &mut app.video.codec_audio,
            &audios,
          );
        });
      });

      ui.add_space(10.0);
      widgets::toggle_switch(ui, t, &mut app.video.somente_audio, "Somente áudio (-vn)");

      if !app.video.somente_audio
        && let Some((min, max, _)) = catalog::faixa_video(app.video.codec_video)
      {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
          widgets::hud_label(ui, t, "Qualidade de vídeo");
          ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
              egui::RichText::new(format!("{}", app.video.qualidade_video))
                .font(FontId::new(12.0, FontFamily::Monospace))
                .color(t.accent_ink),
            );
          });
        });
        ui.add(egui::Slider::new(&mut app.video.qualidade_video, min..=max).show_value(false));
      }

      ui.add_space(8.0);
      ui.horizontal(|ui| {
        widgets::hud_label(ui, t, "Áudio (kbps ou nível)");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          ui.label(
            egui::RichText::new(format!("{}", app.video.qualidade_audio))
              .font(FontId::new(12.0, FontFamily::Monospace))
              .color(t.accent_ink),
          );
        });
      });
      ui.add(egui::Slider::new(&mut app.video.qualidade_audio, 0..=320).show_value(false));
    });
  };

  let draw_right = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Resumo da conversão", None);
      ui.add_space(12.0);
      let ext = catalog::container(app.video.container).extensao;
      widgets::kv_row(
        ui,
        t,
        "Container",
        catalog::container(app.video.container).rotulo,
        true,
      );
      ui.add_space(6.0);
      widgets::kv_row(ui, t, "Extensão", &format!(".{ext}"), false);
      ui.add_space(6.0);
      widgets::kv_row(
        ui,
        t,
        "Vídeo",
        if app.video.somente_audio {
          "Removido (-vn)"
        } else {
          catalog::codec_video(app.video.codec_video).rotulo
        },
        false,
      );
      ui.add_space(6.0);
      widgets::kv_row(
        ui,
        t,
        "Áudio",
        catalog::codec_audio(app.video.codec_audio).rotulo,
        false,
      );

      ui.add_space(16.0);
      let pode = !app.estado.ocupado && !app.arquivo_video.as_os_str().is_empty();
      ui.add_enabled_ui(pode, |ui| {
        if widgets::full_button(ui, t, "Converter vídeo", ButtonStyle::Primary, 38.0).clicked() {
          app.iniciar_video();
        }
      });
      if app.estado.ocupado {
        ui.add_space(8.0);
        if widgets::full_button(ui, t, "Cancelar", ButtonStyle::Danger, 32.0).clicked() {
          app.estado.cancelar.store(true, Ordering::Relaxed);
        }
      }
    });

    ui.add_space(12.0);
    widgets::card_compact(ui, t, t.sunken, |ui| {
      ui.horizontal(|ui| {
        widgets::hud_label(ui, t, "Dependência");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          let ok = app.dep_localizada(Dependencia::Ffmpeg);
          widgets::status_pill(
            ui,
            t,
            if ok { "FFmpeg OK" } else { "FFmpeg FALTA" },
            if ok { Tone::Good } else { Tone::Bad },
          );
        });
      });
    });
  };

  if two_col {
    ui.horizontal_top(|ui| {
      ui.spacing_mut().item_spacing.x = gap;
      ui.allocate_ui_with_layout(
        vec2(left_w.max(200.0), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(left_w.max(200.0));
          draw_left(ui, app);
        },
      );
      ui.allocate_ui_with_layout(
        vec2(right_w.max(180.0), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(right_w.max(180.0));
          draw_right(ui, app);
        },
      );
    });
  } else {
    draw_left(ui, app);
    ui.add_space(14.0);
    draw_right(ui, app);
  }
}

fn view_preferencias(app: &mut App, ui: &mut Ui, t: &Tokens) {
  page_header(
    ui,
    t,
    "Preferências",
    &format!(
      "Configuração persistida em {}",
      app.cfg.caminho_ini.display()
    ),
    |_| {},
  );

  let avail = ui.available_width();
  let side_w = 180.0;
  let gap = 18.0;
  let content_w = (avail - side_w - gap).max(320.0);

  ui.horizontal_top(|ui| {
    ui.spacing_mut().item_spacing.x = gap;

    // Rail lateral estilo ArtCraft Settings
    ui.allocate_ui_with_layout(
      vec2(side_w, 0.0),
      egui::Layout::top_down(egui::Align::Min),
      |ui| {
        ui.set_width(side_w);
        egui::Frame::new()
        .fill(t.surface)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO)
        .show(ui, |ui| {
          for (sec, label) in [
            (SecaoPrefs::Geral, "Geral"),
            (SecaoPrefs::Aparencia, "Aparência"),
            (SecaoPrefs::Cookies, "Cookies e rede"),
          ] {
            let active = app.secao_prefs == sec;
            let (rect, resp) = ui.allocate_exact_size(vec2(side_w - 2.0, 36.0), Sense::click());
            let fill = if active {
              t.segment_selected
            } else if resp.hovered() {
              t.hover
            } else {
              t.surface
            };
            ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
            if active {
              let bar = Rect::from_min_max(rect.left_top(), pos2(rect.left() + 2.0, rect.bottom()));
              ui.painter().rect_filled(bar, CornerRadius::ZERO, t.accent);
            }
            ui.painter().text(
              pos2(rect.left() + 14.0, rect.center().y),
              Align2::LEFT_CENTER,
              label,
              FontId::new(13.0, if active { fam_semibold() } else { fam_medium() }),
              if active { t.ink_strong } else { t.muted },
            );
            if resp.clicked() {
              app.secao_prefs = sec;
            }
            if resp.hovered() {
              ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
          }
        });
    });

    // Conteúdo da seção
    ui.allocate_ui_with_layout(
      vec2(content_w, 0.0),
      egui::Layout::top_down(egui::Align::Min),
      |ui| {
        ui.set_width(content_w);
        match app.secao_prefs {
        SecaoPrefs::Geral => {
          widgets::card(ui, t, |ui| {
            widgets::card_title(ui, t, "Geral", Some("Comportamento padrão para novos downloads."));
            ui.add_space(12.0);

            widgets::hud_label(ui, t, "Pasta de destino padrão");
            ui.add_space(3.0);
            ui.horizontal(|ui| {
              let btn_w = 94.0;
              let edit_w = (ui.available_width() - btn_w - 8.0).max(160.0);
              ui.add_sized(
                [edit_w, 32.0],
                egui::TextEdit::singleline(&mut app.cfg.pasta_destino)
                  .margin(egui::Margin::symmetric(10, 7)),
              );
              if widgets::action_button(ui, t, "Procurar…", ButtonStyle::Secondary, btn_w, 32.0).clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
              {
                app.cfg.pasta_destino = p.to_string_lossy().into_owned();
              }
            });

            ui.add_space(10.0);
            let modos_nome = vec![
              (0, "Título do site (yt-dlp)".into()),
              (1, "Padrão Synapse".into()),
              (2, "Definir nome".into()),
            ];
            widgets::combo_field(ui, t, "pref_nome", "Nomeação de arquivos", &mut app.cfg.modo_nome, &modos_nome);
            if app.cfg.modo_nome == 2 {
              ui.add_space(8.0);
              ui.add_sized(
                [ui.available_width(), 32.0],
                egui::TextEdit::singleline(&mut app.cfg.nome_arquivo)
                  .hint_text("nome_padrao")
                  .margin(egui::Margin::symmetric(10, 7)),
              );
            }

            ui.add_space(10.0);
            let formatos: Vec<(usize, String)> = synapse_core::config::FORMATOS_VIDEO_NOMES
              .iter()
              .enumerate()
              .map(|(i, s)| (i, s.to_string()))
              .collect();
            widgets::combo_field(ui, t, "pref_fmt", "Qualidade de vídeo padrão", &mut app.cfg.formato_video, &formatos);

            ui.add_space(12.0);
            widgets::toggle_switch(
              ui,
              t,
              &mut app.cfg.verificar_atualizacoes,
              "Verificar atualizações automaticamente",
            );
          });
        }
        SecaoPrefs::Aparencia => {
          widgets::card(ui, t, |ui| {
            widgets::card_title(ui, t, "Aparência", Some("Tema e cor de destaque no estilo ArtCraft Launcher."));
            ui.add_space(12.0);

            widgets::hud_label(ui, t, "Modo de cor");
            ui.add_space(4.0);
            let tema_antes = app.tema;
            widgets::segmented_choice(
              ui,
              t,
              "pref_tema",
              &mut app.tema,
              &[(theme::ModoTema::Escuro, "Escuro"), (theme::ModoTema::Claro, "Claro")],
            );
            if app.tema != tema_antes {
              app.salvar_aparencia();
            }

            ui.add_space(14.0);
            widgets::hud_label(ui, t, "Cor de destaque");
            ui.add_space(6.0);
            let gap_s = 10.0;
            let sw = ((ui.available_width() - gap_s) * 0.5).floor().max(140.0);
            for pair in Acento::TODOS.chunks(2) {
              ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap_s;
                for &ac in pair {
                  let active = app.acento == ac;
                  let (fill_c, _) = ac.cores(t.dark);
                  let (rect, resp) = ui.allocate_exact_size(vec2(sw, 56.0), Sense::click());
                  let bg = if active { t.selected } else if resp.hovered() { t.hover } else { t.sunken };
                  let bd = if active { fill_c } else { t.line };
                  ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
                  ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, bd), StrokeKind::Inside);
                  if active {
                    widgets::paint_underline(ui.painter(), rect, fill_c);
                  }
                  let chip = Rect::from_min_size(pos2(rect.left() + 12.0, rect.center().y - 10.0), vec2(20.0, 20.0));
                  ui.painter().rect_filled(chip, CornerRadius::ZERO, fill_c);
                  ui.painter().text(
                    pos2(chip.right() + 10.0, rect.center().y - 8.0),
                    Align2::LEFT_CENTER,
                    ac.rotulo(),
                    FontId::new(13.0, fam_semibold()),
                    t.ink_strong,
                  );
                  ui.painter().text(
                    pos2(chip.right() + 10.0, rect.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    ac.descricao(),
                    FontId::new(11.0, FontFamily::Proportional),
                    t.muted,
                  );
                  if resp.clicked() {
                    app.acento = ac;
                    app.salvar_aparencia();
                  }
                  if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                  }
                }
              });
              ui.add_space(gap_s);
            }
          });
        }
        SecaoPrefs::Cookies => {
          widgets::card(ui, t, |ui| {
            widgets::card_title(ui, t, "Cookies e autenticação", Some("Útil para downloads de conteúdo autenticado via yt-dlp."));
            ui.add_space(12.0);

            widgets::hud_label(ui, t, "Origem dos cookies");
            ui.add_space(4.0);
            widgets::segmented_choice(
              ui,
              t,
              "pref_cookies",
              &mut app.cfg.modo_cookies,
              &[(0, "Desativado"), (1, "Navegador"), (2, "cookies.txt")],
            );

            ui.add_space(12.0);
            if app.cfg.modo_cookies == 1 {
              let navegadores: Vec<(usize, String)> = synapse_core::config::NAVEGADORES_NOMES
                .iter()
                .enumerate()
                .skip(1)
                .map(|(i, s)| (i, s.to_string()))
                .collect();
              widgets::combo_field(ui, t, "pref_nav", "Navegador", &mut app.cfg.navegador_cookies, &navegadores);
            } else if app.cfg.modo_cookies == 2 {
              widgets::hud_label(ui, t, "Arquivo cookies.txt");
              ui.add_space(3.0);
              ui.horizontal(|ui| {
                let btn_w = 94.0;
                let edit_w = (ui.available_width() - btn_w - 8.0).max(160.0);
                ui.add_sized(
                  [edit_w, 32.0],
                  egui::TextEdit::singleline(&mut app.cfg.arquivo_cookies)
                    .margin(egui::Margin::symmetric(10, 7)),
                );
                if widgets::action_button(ui, t, "Procurar…", ButtonStyle::Secondary, btn_w, 32.0).clicked()
                  && let Some(p) = rfd::FileDialog::new().add_filter("Cookies", &["txt"]).pick_file()
                {
                  app.cfg.arquivo_cookies = p.to_string_lossy().into_owned();
                }
              });
            }

            if let Err(erro) = app.cfg.validar_cookies() {
              ui.add_space(8.0);
              ui.label(egui::RichText::new(erro).color(t.warn));
            }
            ui.add_space(8.0);
            ui.label(
              egui::RichText::new(
                "Para cookies.txt, use uma exportação Netscape ainda válida. O yt-dlp pode não ler o perfil enquanto o navegador estiver aberto; feche-o ou use o arquivo. O Synapse não fecha o navegador automaticamente.",
              )
              .color(t.muted),
            );
          });
        }
      }

      ui.add_space(14.0);
      ui.horizontal(|ui| {
        if widgets::action_button(ui, t, "Salvar preferências", ButtonStyle::Primary, 152.0, 34.0).clicked() {
          app.cfg.ini.gravar("tema", app.tema.chave());
          app.cfg.ini.gravar("acento", app.acento.chave());
          match app
            .cfg
            .validar_cookies()
            .and_then(|()| app.cfg.salvar().map_err(|e| format!("Erro ao salvar preferências: {e}")))
          {
            Ok(()) => {
              app.download.pasta = app.cfg.pasta_destino_efetiva();
              app.pasta_download_text = app.download.pasta.to_string_lossy().into_owned();
              app.aviso.clear();
              app.sucesso = "Preferências salvas em synapse.ini.".into();
              app.estado.registrar("[OK] preferências salvas");
              app.recarregar_previews_com_cookies();
            }
            Err(e) => {
              app.sucesso.clear();
              app.aviso = e;
            }
          }
        }
        if widgets::action_button(ui, t, "Restaurar padrões", ButtonStyle::Secondary, 136.0, 34.0).clicked() {
          app.cfg.restaurar_padroes();
          app.sucesso.clear();
          app.aviso.clear();
        }
      });
    });
  });
}

fn view_sobre(app: &mut App, ui: &mut Ui, t: &Tokens) {
  let verificando = app.verificando_deps;
  page_header(
    ui,
    t,
    "Sobre e diagnóstico",
    "Informações da build e verificação das ferramentas externas.",
    |ui| {
      ui.add_enabled_ui(!verificando, |ui| {
        if widgets::icon_button(
          ui,
          t,
          Icon::Refresh,
          false,
          30.0,
          "Reverificar dependências",
        )
        .clicked()
        {
          app.atualizar_dependencias_async();
        }
      });
    },
  );

  // Hero card
  widgets::card(ui, t, |ui| {
    ui.horizontal(|ui| {
      if let Some(tex) = &app.icone_tex {
        ui.add(egui::Image::new((tex.id(), vec2(68.0, 68.0))));
        ui.add_space(10.0);
      }
      ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.horizontal(|ui| {
          ui.label(
            egui::RichText::new("Synapse")
              .font(FontId::new(22.0, fam_bold()))
              .color(t.ink_strong),
          );
          widgets::status_pill(ui, t, &format!("v{VERSAO_APP}"), Tone::Accent);
        });
        ui.label(
          egui::RichText::new("A ponte entre a web e a timeline.")
            .font(FontId::new(13.5, fam_medium()))
            .color(t.ink),
        );
        ui.label(
          egui::RichText::new(
            "Port Rust multiplataforma · Windows, Linux, macOS e FreeBSD · Autor: Duan Lee",
          )
          .font(FontId::new(12.0, FontFamily::Proportional))
          .color(t.muted),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
          if widgets::action_button(
            ui,
            t,
            "Documentação online",
            ButtonStyle::Secondary,
            148.0,
            28.0,
          )
          .clicked()
          {
            let _ = open::that(URL_DOCS);
          }
          if widgets::action_button(
            ui,
            t,
            "Releases no GitHub",
            ButtonStyle::AccentOutline,
            140.0,
            28.0,
          )
          .clicked()
          {
            let _ = open::that(URL_RELEASES);
          }
        });
      });
    });
  });

  ui.add_space(16.0);
  widgets::hud_label(ui, t, "Diagnóstico de dependências");
  ui.add_space(6.0);

  // Tabela estilo ArtCraft Launcher
  egui::Frame::new()
    .fill(t.surface)
    .stroke(t.hairline())
    .corner_radius(CornerRadius::ZERO)
    .show(ui, |ui| {
      egui::Frame::new()
        .fill(t.table_header)
        .inner_margin(egui::Margin::symmetric(14, 8))
        .show(ui, |ui| {
          ui.horizontal(|ui| {
            ui.allocate_ui(vec2(140.0, 16.0), |ui| {
              widgets::hud_label(ui, t, "Ferramenta")
            });
            ui.allocate_ui(vec2(84.0, 16.0), |ui| widgets::hud_label(ui, t, "Status"));
            ui.allocate_ui(vec2(260.0, 16.0), |ui| widgets::hud_label(ui, t, "Caminho"));
            widgets::hud_label(ui, t, "Versão");
          });
        });

      for snap in &app.deps_snapshot {
        widgets::divider(ui, t);
        egui::Frame::new()
          .inner_margin(egui::Margin::symmetric(14, 10))
          .show(ui, |ui| {
            ui.horizontal(|ui| {
              ui.allocate_ui(vec2(140.0, 20.0), |ui| {
                ui.label(
                  egui::RichText::new(snap.dep.rotulo())
                    .font(FontId::new(13.0, fam_semibold()))
                    .color(t.ink_strong),
                );
              });
              ui.allocate_ui(vec2(84.0, 20.0), |ui| {
                if app.verificando_deps {
                  widgets::status_pill(ui, t, "CHECANDO", Tone::Neutral);
                } else if snap.caminho.is_some() {
                  widgets::status_pill(ui, t, "OK", Tone::Good);
                } else {
                  widgets::status_pill(ui, t, "FALTA", Tone::Bad);
                }
              });
              ui.allocate_ui(vec2(260.0, 20.0), |ui| {
                let path_str = snap
                  .caminho
                  .as_ref()
                  .map(|p| p.display().to_string())
                  .unwrap_or_else(|| "Não localizado no PATH ou [dependencies]".into());
                ui.label(
                  egui::RichText::new(path_str)
                    .font(FontId::new(11.5, FontFamily::Monospace))
                    .color(if snap.caminho.is_some() {
                      t.muted
                    } else {
                      t.faint
                    }),
                );
              });
              let ver = snap.versao.as_deref().unwrap_or("—");
              ui.label(
                egui::RichText::new(ver)
                  .font(FontId::new(11.5, FontFamily::Monospace))
                  .color(t.faint),
              );
            });
          });
      }
    });
}
