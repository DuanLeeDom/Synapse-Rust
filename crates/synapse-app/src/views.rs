use std::path::PathBuf;
use std::sync::atomic::Ordering;

use crate::andamento;

use eframe::egui::{
  self, Align2, Color32, CornerRadius, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind, Ui,
  pos2, vec2,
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
use crate::{Aba, App, SecaoPrefs};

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

/// Presets de dimensões comuns para vídeo, redes sociais e cinema.
const PRESETS_DIMENSOES: [(&str, i32, i32); 10] = [
  ("1920 × 1080 · Full HD (16:9)", 1920, 1080),
  ("1280 × 720 · HD (16:9)", 1280, 720),
  ("3840 × 2160 · 4K (16:9)", 3840, 2160),
  ("1080 × 1080 · Quadrado (1:1)", 1080, 1080),
  ("1080 × 1350 · Instagram (4:5)", 1080, 1350),
  ("1080 × 1920 · Vertical (9:16)", 1080, 1920),
  ("720 × 1280 · Vertical HD (9:16)", 720, 1280),
  ("2560 × 1080 · Ultrawide (21:9)", 2560, 1080),
  ("1600 × 900 · HD+ (16:9)", 1600, 900),
  ("1080 × 608 · Social (16:9)", 1080, 608),
];

const PROPORCOES_CONHECIDAS: [(f32, &str, &str); 10] = [
  (1.0, "1:1", "Quadrado"),
  (16.0 / 9.0, "16:9", "Widescreen"),
  (9.0 / 16.0, "9:16", "Vertical"),
  (4.0 / 3.0, "4:3", "Clássico"),
  (3.0 / 4.0, "3:4", "Retrato"),
  (4.0 / 5.0, "4:5", "Retrato social"),
  (21.0 / 9.0, "21:9", "Ultrawide"),
  (3.0 / 2.0, "3:2", "Fotografia"),
  (2.0 / 3.0, "2:3", "Retrato fotográfico"),
  (2.0 / 1.0, "2:1", "Cinema"),
];

fn mdc(mut a: u32, mut b: u32) -> u32 {
  while b != 0 {
    (a, b) = (b, a % b);
  }
  a.max(1)
}

/// Identifica a proporção por aproximação (tolerância de 2%) ou reduz por MDC.
fn identificar_proporcao(largura: i32, altura: i32) -> (String, &'static str) {
  if largura <= 0 || altura <= 0 {
    return ("—".into(), "Indefinida");
  }
  let r = largura as f32 / altura as f32;
  if let Some((_, prop, nome)) = PROPORCOES_CONHECIDAS
    .iter()
    .find(|(alvo, _, _)| (r - alvo).abs() / alvo < 0.02)
  {
    return ((*prop).into(), *nome);
  }
  let div = mdc(largura.unsigned_abs(), altura.unsigned_abs());
  (
    format!(
      "{}:{}",
      largura.unsigned_abs() / div,
      altura.unsigned_abs() / div
    ),
    "Personalizada",
  )
}

/// Desenha uma miniatura proporcional usando a cor de destaque do tema atual.
fn previa_dimensoes(ui: &mut Ui, t: &Tokens, largura: i32, altura: i32) {
  let (caixa, _) = ui.allocate_exact_size(vec2(96.0, 64.0), egui::Sense::hover());
  ui.painter()
    .rect_filled(caixa, CornerRadius::ZERO, t.sunken);
  ui.painter().rect_stroke(
    caixa,
    CornerRadius::ZERO,
    Stroke::new(1.0_f32, t.line),
    StrokeKind::Inside,
  );
  if largura > 0 && altura > 0 {
    let escala =
      ((caixa.width() - 12.0) / largura as f32).min((caixa.height() - 12.0) / altura as f32);
    let tam = vec2(
      (largura as f32 * escala).max(4.0),
      (altura as f32 * escala).max(4.0),
    );
    let ret = egui::Rect::from_center_size(caixa.center(), tam);
    ui.painter()
      .rect_filled(ret, CornerRadius::ZERO, theme::tint(t.accent, 0.28));
    ui.painter().rect_stroke(
      ret,
      CornerRadius::ZERO,
      Stroke::new(1.5_f32, t.accent),
      StrokeKind::Inside,
    );
  }
}

/// Renderiza o favicon do site (ou spinner enquanto carrega).
fn icone_site_analise(
  ui: &mut Ui,
  t: &Tokens,
  favicon: Option<&crate::queue::Preview>,
  tamanho: f32,
) {
  match favicon {
    Some(crate::queue::Preview::Ready(textura)) => {
      let original = textura.size_vec2();
      let escala = (tamanho / original.x).min(tamanho / original.y);
      ui.add(egui::Image::new((textura.id(), original * escala)));
    }
    Some(crate::queue::Preview::Loading) => {
      let (caixa, _) = ui.allocate_exact_size(vec2(tamanho, tamanho), Sense::hover());
      ui.scope_builder(
        egui::UiBuilder::new()
          .max_rect(caixa)
          .layout(egui::Layout::centered_and_justified(
            egui::Direction::LeftToRight,
          )),
        |ui| {
          ui.spinner();
        },
      );
    }
    Some(crate::queue::Preview::Unavailable(_)) | None => {
      let (caixa, _) = ui.allocate_exact_size(vec2(tamanho, tamanho), Sense::hover());
      ui.painter()
        .circle_stroke(caixa.center(), tamanho * 0.36, Stroke::new(1.0_f32, t.faint));
    }
  }
}

/// Rótulo amigável combinando domínio e serviço identificado pelo yt-dlp (quando distinto).
fn rotulo_origem(site: &str, meta: Option<&crate::analise::Metadados>) -> String {
  let Some(servico) = meta.and_then(|m| m.extractor.as_deref()) else {
    return site.to_string();
  };
  let s_low = servico.to_ascii_lowercase();
  if site.to_ascii_lowercase().contains(&s_low) || s_low == "generic" {
    site.to_string()
  } else {
    format!("{servico} · {site}")
  }
}

/// Capa/miniatura da análise prévia, usando o mesmo enum `Preview` da fila.
fn miniatura_analise(
  ui: &mut Ui,
  t: &Tokens,
  preview: Option<&crate::queue::Preview>,
  tamanho: egui::Vec2,
  em_andamento: bool,
  texto_vazio: &str,
) {
  let (caixa, _) = ui.allocate_exact_size(tamanho, Sense::hover());
  ui.painter()
    .rect_filled(caixa, CornerRadius::ZERO, t.control);
  ui.painter().rect_stroke(
    caixa,
    CornerRadius::ZERO,
    Stroke::new(1.0_f32, t.line),
    StrokeKind::Inside,
  );
  ui.scope_builder(
    egui::UiBuilder::new()
      .max_rect(caixa)
      .layout(egui::Layout::centered_and_justified(
        egui::Direction::LeftToRight,
      )),
    |ui| match preview {
      Some(crate::queue::Preview::Loading) => {
        if texto_vazio.is_empty() {
          ui.spinner();
        } else {
          ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
              egui::RichText::new("Carregando capa…")
                .font(FontId::new(11.0, fam_medium()))
                .color(t.muted),
            );
          });
        }
      }
      Some(crate::queue::Preview::Ready(textura)) => {
        let original = textura.size_vec2();
        let escala = (tamanho.x / original.x).min(tamanho.y / original.y);
        ui.add(egui::Image::new((textura.id(), original * escala)));
      }
      Some(crate::queue::Preview::Unavailable(_)) => {
        ui.label(
          egui::RichText::new(if texto_vazio.is_empty() {
            "—"
          } else {
            texto_vazio
          })
          .font(FontId::new(11.0, FontFamily::Proportional))
          .color(t.faint),
        );
      }
      None if em_andamento => {
        if texto_vazio.is_empty() {
          ui.spinner();
        } else {
          ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
              egui::RichText::new("Identificando mídia e capa…")
                .font(FontId::new(11.0, fam_medium()))
                .color(t.muted),
            );
          });
        }
      }
      None => {
        ui.label(
          egui::RichText::new(if texto_vazio.is_empty() {
            "—"
          } else {
            texto_vazio
          })
          .font(FontId::new(11.0, FontFamily::Proportional))
          .color(t.faint),
        );
      }
    },
  );
}

#[allow(clippy::too_many_arguments)]
fn render_item_analise(
  ui: &mut Ui,
  t: &Tokens,
  r: &crate::analise::Resultado,
  miniatura: Option<&crate::queue::Preview>,
  favicon: Option<&crate::queue::Preview>,
  padrao: &synapse_core::download_model::DownloadOpcoes,
  analise_efetiva: &synapse_core::download_model::DownloadOpcoes,
  nome_saida: &str,
  expandido: bool,
  ajuste: Option<&crate::analise::AjusteItem>,
  compacto: bool,
  acao_remover: &mut Option<String>,
  acao_reanalisar: &mut Option<String>,
  acao_toggle_detalhes: &mut Option<String>,
  acao_ajuste: &mut Option<(String, crate::analise::AjusteItem)>,
  acao_limpar_ajuste: &mut Option<String>,
) {
  let em_curso = matches!(
    r.estado,
    crate::analise::EstadoAnalise::Pendente | crate::analise::EstadoAnalise::Analisando
  );
  let tem_override = ajuste.is_some_and(crate::analise::AjusteItem::tem_override);
  let audio_auto = !tem_override
    && r
      .meta
      .as_ref()
      .is_some_and(|m| m.tipo() == crate::analise::TipoMidia::Audio);
  let origem_texto = rotulo_origem(&r.site, r.meta.as_ref());

  let frame_fill = if matches!(r.estado, crate::analise::EstadoAnalise::Erro(_)) {
    theme::tint(t.bad, if t.dark { 0.08 } else { 0.05 })
  } else {
    t.sunken
  };
  let frame_stroke = if matches!(r.estado, crate::analise::EstadoAnalise::Erro(_)) {
    Stroke::new(1.0_f32, theme::tint(t.bad, 0.35))
  } else {
    t.hairline()
  };

  let render_selo_estado = |ui: &mut Ui| match &r.estado {
    crate::analise::EstadoAnalise::Analisando => {
      ui.spinner();
      widgets::status_pill(ui, t, "IDENTIFICANDO", Tone::Warn);
    }
    crate::analise::EstadoAnalise::Pendente => {
      widgets::status_pill(ui, t, "AGUARDANDO", Tone::Neutral);
    }
    crate::analise::EstadoAnalise::Erro(_) => {
      widgets::status_pill(ui, t, "ERRO", Tone::Bad);
    }
    crate::analise::EstadoAnalise::Pronto => {
      if let Some(meta) = &r.meta {
        let tom = match meta.tipo() {
          crate::analise::TipoMidia::Audio => Tone::Good,
          crate::analise::TipoMidia::Playlist => Tone::Warn,
          _ => Tone::Accent,
        };
        widgets::status_pill(ui, t, meta.tipo().rotulo(), tom);
      }
      if tem_override {
        widgets::status_pill(ui, t, "AJUSTADO", Tone::Accent);
      }
    }
  };

  let render_corpo_texto = |ui: &mut Ui| {
    let titulo = r
      .meta
      .as_ref()
      .and_then(|m| m.titulo.as_deref())
      .unwrap_or(&r.url);
    ui.add(
      egui::Label::new(
        egui::RichText::new(titulo)
          .font(FontId::new(
            if compacto { 12.0 } else { 13.5 },
            if compacto { fam_semibold() } else { fam_bold() },
          ))
          .color(t.ink_strong),
      )
      .wrap_mode(if compacto {
        egui::TextWrapMode::Truncate
      } else {
        egui::TextWrapMode::Wrap
      }),
    );

    match &r.estado {
      crate::analise::EstadoAnalise::Erro(msg) => {
        ui.add(
          egui::Label::new(
            egui::RichText::new(msg.as_str())
              .font(FontId::new(11.5, FontFamily::Proportional))
              .color(t.bad),
          )
          .wrap(),
        );
      }
      crate::analise::EstadoAnalise::Pronto => {
        if let Some(meta) = &r.meta {
          let info = meta.formato_info();
          if !info.is_empty() {
            ui.add(
              egui::Label::new(
                egui::RichText::new(info)
                  .font(FontId::new(11.0, FontFamily::Proportional))
                  .color(t.muted),
              )
              .truncate(),
            );
          }
          let orig = crate::analise::nome_original(meta).unwrap_or_else(|| "—".into());
          ui.add(
            egui::Label::new(
              egui::RichText::new(format!("Origem: {orig}"))
                .font(FontId::new(10.5, FontFamily::Monospace))
                .color(t.faint),
            )
            .truncate(),
          );
          ui.add(
            egui::Label::new(
              egui::RichText::new(format!("Saída:  {nome_saida}"))
                .font(FontId::new(10.5, FontFamily::Monospace))
                .color(t.accent_ink),
            )
            .truncate(),
          );
          if audio_auto {
            ui.label(
              egui::RichText::new("Áudio detectado — será adicionado como somente áudio.")
                .font(FontId::new(10.5, FontFamily::Proportional))
                .color(t.good),
            );
          }
        }
      }
      _ => {
        ui.add(
          egui::Label::new(
            egui::RichText::new("Consultando título, capa e metadados via yt-dlp…")
              .font(FontId::new(11.0, FontFamily::Proportional))
              .color(t.faint),
          )
          .truncate(),
        );
      }
    }
  };

  egui::Frame::new()
    .fill(frame_fill)
    .stroke(frame_stroke)
    .corner_radius(CornerRadius::ZERO)
    .inner_margin(egui::Margin::same(if compacto { 8 } else { 10 }))
    .show(ui, |ui| {
      ui.set_width(ui.available_width());

      if !compacto {
        // Modo individual: capa em destaque em largura total + barra de origem com favicon
        let capa_w = ui.available_width().max(180.0);
        let capa_h = (capa_w * 9.0 / 16.0).clamp(112.0, 180.0);
        miniatura_analise(
          ui,
          t,
          miniatura,
          vec2(capa_w, capa_h),
          em_curso,
          "Sem capa disponível",
        );
        ui.add_space(8.0);

        ui.horizontal(|ui| {
          ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (seta, dica) = if expandido {
              (Icon::ChevronUp, "Ocultar detalhes e ajustes")
            } else {
              (Icon::ChevronDown, "Ver detalhes e ajustar item")
            };
            if widgets::icon_button(ui, t, seta, expandido, 22.0, dica).clicked() {
              *acao_toggle_detalhes = Some(r.url.clone());
            }
            if matches!(r.estado, crate::analise::EstadoAnalise::Erro(_))
              && widgets::icon_button(ui, t, Icon::Refresh, false, 22.0, "Tentar novamente")
                .clicked()
            {
              *acao_reanalisar = Some(r.url.clone());
            }

            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
              ui.spacing_mut().item_spacing.x = 6.0;
              icone_site_analise(ui, t, favicon, 16.0);
              ui.add(
                egui::Label::new(
                  egui::RichText::new(&origem_texto)
                    .font(FontId::new(11.5, fam_semibold()))
                    .color(t.ink),
                )
                .truncate(),
              );
              render_selo_estado(ui);
            });
          });
        });

        ui.add_space(4.0);
        ui.vertical(|ui| {
          ui.spacing_mut().item_spacing.y = 3.0;
          render_corpo_texto(ui);
        });
      } else {
        // Modo em lote: miniatura lateral compacta + favicon sempre visível ao lado do site
        ui.horizontal_top(|ui| {
          ui.spacing_mut().item_spacing.x = 10.0;
          miniatura_analise(ui, t, miniatura, vec2(84.0, 47.0), em_curso, "");

          ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.horizontal(|ui| {
              ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if widgets::icon_button(ui, t, Icon::Close, false, 22.0, "Remover URL da análise")
                  .clicked()
                {
                  *acao_remover = Some(r.url.clone());
                }
                let (seta, dica) = if expandido {
                  (Icon::ChevronUp, "Ocultar detalhes e ajustes")
                } else {
                  (Icon::ChevronDown, "Ver detalhes e ajustar item")
                };
                if widgets::icon_button(ui, t, seta, expandido, 22.0, dica).clicked() {
                  *acao_toggle_detalhes = Some(r.url.clone());
                }
                if matches!(r.estado, crate::analise::EstadoAnalise::Erro(_))
                  && widgets::icon_button(ui, t, Icon::Refresh, false, 22.0, "Tentar novamente")
                    .clicked()
                {
                  *acao_reanalisar = Some(r.url.clone());
                }

                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                  ui.spacing_mut().item_spacing.x = 6.0;
                  render_selo_estado(ui);
                  icone_site_analise(ui, t, favicon, 14.0);
                  ui.add(
                    egui::Label::new(
                      egui::RichText::new(&origem_texto)
                        .font(FontId::new(11.0, fam_medium()))
                        .color(t.muted),
                    )
                    .truncate(),
                  );
                });
              });
            });
            render_corpo_texto(ui);
          });
        });
      }

      if expandido {
        ui.add_space(6.0);
        widgets::divider(ui, t);
        ui.add_space(6.0);

        egui::Grid::new(("analise_detalhes", &r.url))
          .num_columns(2)
          .spacing([14.0, 3.0])
          .show(ui, |ui| {
            let mut campo = |nome: &str, valor: String| {
              ui.label(
                egui::RichText::new(nome)
                  .font(FontId::new(11.0, fam_medium()))
                  .color(t.faint),
              );
              ui.add(
                egui::Label::new(
                  egui::RichText::new(valor)
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .color(t.ink),
                )
                .wrap(),
              );
              ui.end_row();
            };
            if let Some(meta) = &r.meta {
              if let Some(serv) = &meta.extractor {
                campo("Serviço", serv.clone());
              }
              if let Some(up) = &meta.uploader {
                campo("Autor / Canal", up.clone());
              }
              let codecs = match (&meta.vcodec, &meta.acodec) {
                (Some(v), Some(a)) => format!("{v} / {a}"),
                (Some(v), None) => v.clone(),
                (None, Some(a)) => format!("{a} (áudio)"),
                (None, None) => "Não informado".into(),
              };
              campo("Codecs origem", codecs);
              if let Some(av) = &meta.availability {
                campo("Disponibilidade", av.clone());
              }
              if let Some(id) = &meta.id {
                campo("ID", id.clone());
              }
              campo(
                "Processamento",
                format!(
                  "{} · {}",
                  if analise_efetiva.modo_conteudo == ModoConteudo::Audio {
                    "Somente áudio"
                  } else {
                    "Vídeo + áudio"
                  },
                  catalog::container(analise_efetiva.container).rotulo
                ),
              );
            }
            if let Some(detalhe) = &r.detalhe_erro {
              campo("Detalhe yt-dlp", detalhe.clone());
            }
          });

        if matches!(r.estado, crate::analise::EstadoAnalise::Pronto) {
          ui.add_space(6.0);
          widgets::hud_label(ui, t, "Ajuste individual");
          ui.add_space(3.0);
          let mut atual = ajuste.cloned().unwrap_or_default();
          let antes = atual.clone();
          let mut modo_sel = match atual.modo_conteudo {
            None => 0_u8,
            Some(ModoConteudo::Video) => 1_u8,
            Some(ModoConteudo::Audio) => 2_u8,
          };
          ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let opcoes_modo = [(0_u8, "Padrão"), (1_u8, "Vídeo"), (2_u8, "Áudio")];
            for (val, rotulo) in opcoes_modo {
              if ui.selectable_label(modo_sel == val, rotulo).clicked() {
                modo_sel = val;
              }
            }
            atual.modo_conteudo = match modo_sel {
              1 => Some(ModoConteudo::Video),
              2 => Some(ModoConteudo::Audio),
              _ => None,
            };

            let mut base_cont = padrao.clone();
            if let Some(m) = atual.modo_conteudo {
              base_cont.modo_conteudo = m;
            } else if audio_auto {
              base_cont.modo_conteudo = ModoConteudo::Audio;
            }
            base_cont.harmonizar();
            let containers = base_cont.containers_disponiveis();
            let mut cont_sel: Option<Container> = atual.container;
            let texto_cont = match cont_sel {
              None => "Container padrão".to_string(),
              Some(c) => catalog::container(c).rotulo.to_string(),
            };
            egui::ComboBox::from_id_salt(("analise_cont_override", &r.url))
              .selected_text(texto_cont)
              .width(132.0)
              .show_ui(ui, |ui| {
                ui.selectable_value(&mut cont_sel, None, "Container padrão");
                for c in containers {
                  ui.selectable_value(&mut cont_sel, Some(c), catalog::container(c).rotulo);
                }
              });
            atual.container = cont_sel;

            if tem_override
              && widgets::action_button(ui, t, "Restaurar", ButtonStyle::Subtle, 68.0, 22.0)
                .clicked()
            {
              *acao_limpar_ajuste = Some(r.url.clone());
            }
          });
          if atual != antes {
            *acao_ajuste = Some((r.url.clone(), atual));
          }
        }

        ui.add_space(4.0);
        ui.hyperlink_to("Abrir link original", &r.url);
      }
    });
}

/// Categoria de licenciamento do editor: separa projetos open source de softwares
/// comerciais com edição gratuita ou licença paga (que limitam codecs e contêineres).
#[derive(Clone, Copy, PartialEq, Eq)]
enum LicencaEditor {
  ComercialFree,
  ComercialPaga,
  OpenSource,
  Utilitario,
}

fn licenca_editor(p: &video_proc::PerfilEdicao) -> LicencaEditor {
  match p.id {
    "davinci_free" | "lightworks_free" => LicencaEditor::ComercialFree,
    "davinci_studio" | "lightworks" | "premiere_pro" | "filmcraft" => LicencaEditor::ComercialPaga,
    "personalizado" | "arquivo" | "web" => LicencaEditor::Utilitario,
    _ => LicencaEditor::OpenSource,
  }
}

fn categoria_editor(p: &video_proc::PerfilEdicao) -> &'static str {
  match licenca_editor(p) {
    LicencaEditor::ComercialFree => "comercial · edição gratuita",
    LicencaEditor::ComercialPaga => "comercial · licença paga",
    LicencaEditor::OpenSource => "open source",
    LicencaEditor::Utilitario => "perfil utilitário",
  }
}

fn nota_licenca_editor(p: &video_proc::PerfilEdicao) -> &'static str {
  match licenca_editor(p) {
    LicencaEditor::ComercialPaga => {
      "Licença paga: codecs e contêineres completos, sem restrições de royalties."
    }
    LicencaEditor::ComercialFree => "Edição gratuita de software comercial: formatos sujeitos a royalties (MP4/H.264 e MP3 no Linux Free) não estão disponíveis; use MOV com ProRes/DNxHR e WAV/AAC.",
    LicencaEditor::OpenSource => {
      "Projeto open source: codecs e contêineres livres, sem restrições de licença."
    }
    LicencaEditor::Utilitario => {
      "Perfil de destino utilitário, sem vínculo com licença de editor."
    }
  }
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

      let entrada_urls = crate::analise::analisar_entrada(&app.url_texto);
      let n_urls = entrada_urls.validas.len();
      widgets::hud_label(
        ui,
        t,
        if n_urls > 1 {
          "URLs da mídia (uma por linha)"
        } else {
          "URL da mídia"
        },
      );
      ui.add_space(3.0);
      ui.horizontal(|ui| {
        let btn_w = 56.0;
        let edit_w = (ui.available_width() - btn_w - 8.0).max(160.0);
        let resposta = ui.add_sized(
          [edit_w, 72.0],
          egui::TextEdit::multiline(&mut app.url_texto)
            .hint_text("Cole uma ou várias URLs, uma por linha:\nhttps://youtube.com/watch?v=...")
            .margin(egui::Margin::symmetric(10, 7)),
        );
        if resposta.changed() {
          let urls = crate::analise::dividir_urls(&app.url_texto);
          app.download.url = urls.first().cloned().unwrap_or_default();
          app.analise_debounce = Some(std::time::Instant::now());
        }
        if widgets::action_button(ui, t, "Limpar", ButtonStyle::Secondary, btn_w, 72.0).clicked() {
          app.url_texto.clear();
          app.download.url.clear();
          app.analise.limpar();
          app.analise_debounce = None;
        }
      });
      if n_urls > 1 || entrada_urls.duplicatas > 0 || !entrada_urls.invalidas.is_empty() {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
          ui.spacing_mut().item_spacing.x = 10.0;
          if n_urls > 1 {
            ui.label(
              egui::RichText::new(format!("{n_urls} URLs válidas identificadas"))
                .font(FontId::new(11.0, fam_medium()))
                .color(t.accent_ink),
            );
          }
          if entrada_urls.duplicatas > 0 {
            ui.label(
              egui::RichText::new(format!(
                "{} duplicata(s) ignorada(s)",
                entrada_urls.duplicatas
              ))
              .font(FontId::new(11.0, FontFamily::Proportional))
              .color(t.muted),
            );
          }
          if !entrada_urls.invalidas.is_empty() {
            let exemplo = entrada_urls
              .invalidas
              .iter()
              .take(5)
              .cloned()
              .collect::<Vec<_>>()
              .join("\n");
            ui.label(
              egui::RichText::new(format!(
                "{} entrada(s) inválida(s) ignorada(s) (use http:// ou https://)",
                entrada_urls.invalidas.len()
              ))
              .font(FontId::new(11.0, fam_medium()))
              .color(t.warn),
            )
            .on_hover_text(exemplo);
          }
        });
      }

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
      let modo_perfil = app.download.modo_perfil();
      widgets::card_title(
        ui,
        t,
        "Método e formato",
        Some(if modo_perfil {
          "Selecione o editor, o formato do perfil e a opção de áudio."
        } else if somente_ytdlp {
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
          (MetodoDownload::PerfilEditor, "Perfil de editor"),
        ],
      );
      app.download.harmonizar();

      if modo_perfil {
        ui.add_space(10.0);
        let perfis = video_proc::perfis();
        let editores: Vec<(usize, String)> = perfis
          .iter()
          .enumerate()
          .map(|(i, p)| (i, format!("{} · {}", p.nome, categoria_editor(p))))
          .collect();
        let editor_antes = app.download.perfil_editor;
        widgets::combo_field(
          ui,
          t,
          "dl_perfil_editor",
          "Editor de vídeo",
          &mut app.download.perfil_editor,
          &editores,
        );
        if app.download.perfil_editor != editor_antes {
          app.download.perfil_formato = 0;
          app.download.perfil_audio = 0;
        }
        app.download.harmonizar();
        let p = &perfis[app.download.perfil_editor];

        ui.add_space(6.0);
        ui.label(
          egui::RichText::new(p.obs)
            .font(FontId::new(11.5, FontFamily::Proportional))
            .color(t.muted),
        );
        ui.add_space(6.0);
        ui.label(
          egui::RichText::new(nota_licenca_editor(p))
            .font(FontId::new(10.5, FontFamily::Proportional))
            .color(t.faint),
        );

        ui.add_space(10.0);
        let formatos: Vec<(usize, String)> = p
          .formatos
          .iter()
          .enumerate()
          .map(|(i, f)| (i, f.caption.to_string()))
          .collect();
        let formato_antes = app.download.perfil_formato;
        widgets::combo_field(
          ui,
          t,
          "dl_perfil_formato",
          "Formato do perfil",
          &mut app.download.perfil_formato,
          &formatos,
        );
        if app.download.perfil_formato != formato_antes {
          app.download.perfil_audio = 0;
        }
        app.download.harmonizar();
        let f = &p.formatos[app.download.perfil_formato];

        if !f.audios.is_empty() {
          ui.add_space(8.0);
          let audios: Vec<(usize, String)> = f
            .audios
            .iter()
            .enumerate()
            .map(|(i, a)| (i, a.caption.to_string()))
            .collect();
          widgets::combo_field(
            ui,
            t,
            "dl_perfil_audio",
            "Opção de áudio",
            &mut app.download.perfil_audio,
            &audios,
          );
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
          widgets::status_pill(ui, t, &format!("EXT: .{}", f.ext.trim_start_matches('.')), Tone::Accent);
          widgets::status_pill(ui, t, &format!("MERGE: {}", f.merge_format), Tone::Neutral);
          widgets::status_pill(ui, t, categoria_editor(p), Tone::Warn);
          if f.somente_audio {
            widgets::status_pill(ui, t, "SOMENTE ÁUDIO", Tone::Warn);
          }
        });

        ui.add_space(10.0);
        widgets::hud_label(ui, t, "Parâmetros FFmpeg do perfil");
        ui.add_space(4.0);
        widgets::card_compact(ui, t, t.sunken, |ui| {
          let audio = app.download.perfil_audio_ref();
          let comando = format!("{} {}", f.video_params, audio.params);
          ui.horizontal(|ui| {
            ui.label(
              egui::RichText::new(comando.clone())
                .font(FontId::new(12.0, FontFamily::Monospace))
                .color(t.ink),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
              if widgets::icon_button(ui, t, Icon::Copy, false, 26.0, "Copiar parâmetros FFmpeg")
                .clicked()
              {
                ui.ctx().copy_text(comando);
              }
            });
          });
        });
        return;
      }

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

        if app.download.resolucao == EscolhaResolucao::Personalizada {
          ui.add_space(8.0);
          ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let preset_atual = PRESETS_DIMENSOES
              .iter()
              .position(|(_, w, h)| *w == app.download.largura && *h == app.download.altura)
              .unwrap_or(0);
            let mut selecionado = preset_atual;
            let itens: Vec<(usize, String)> = PRESETS_DIMENSOES
              .iter()
              .enumerate()
              .map(|(i, (rotulo, _, _))| (i, (*rotulo).to_string()))
              .collect();
            ui.allocate_ui(vec2(236.0, 52.0), |ui| {
              widgets::combo_field(
                ui,
                t,
                "dl_preset_dim",
                "Preset de dimensão",
                &mut selecionado,
                &itens,
              );
            });
            if selecionado != preset_atual {
              let (_, w, h) = PRESETS_DIMENSOES[selecionado];
              app.download.largura = w;
              app.download.altura = h;
            }

            widgets::hud_label(ui, t, "Prévia da proporção");
            ui.horizontal(|ui| {
              previa_dimensoes(ui, t, app.download.largura, app.download.altura);
              ui.add_space(8.0);
              let (prop, nome) = identificar_proporcao(app.download.largura, app.download.altura);
              ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                  egui::RichText::new(format!(
                    "{} × {}",
                    app.download.largura, app.download.altura
                  ))
                  .font(FontId::new(13.0, fam_semibold()))
                  .color(t.ink_strong),
                );
                ui.label(
                  egui::RichText::new(format!("{prop} · {nome}"))
                    .font(FontId::new(11.5, fam_medium()))
                    .color(t.accent),
                );
                ui.label(
                  egui::RichText::new("Dimensões pares a partir de 16 px; requer recodificação.")
                    .font(FontId::new(10.5, FontFamily::Proportional))
                    .color(t.faint),
                );
              });
            });
          });
        } else if app.download.resolucao == EscolhaResolucao::Predefinida {
          ui.add_space(6.0);
          let altura = catalog::resolucao(app.download.indice_res).altura;
          ui.horizontal(|ui| {
            previa_dimensoes(ui, t, 1920, altura);
            ui.add_space(8.0);
            ui.label(
              egui::RichText::new(format!("≈ 16:9 · até {altura}p"))
                .font(FontId::new(11.5, fam_medium()))
                .color(t.muted),
            );
          });
        }
      }
    });

    // Card 3: Qualidade (apenas quando aplicável)
    let faixa_v = catalog::faixa_video(app.download.codec_video);
    let faixa_a = catalog::faixa_audio(app.download.codec_audio);
    let aceita_br = catalog::codec_video(app.download.codec_video).aceita_taxa_bits;
    if !app.download.modo_perfil()
      && app.download.metodo == MetodoDownload::YtDlpFfmpeg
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
    let urls = crate::analise::dividir_urls(&app.url_texto);
    let modo_lote = urls.len() > 1 && app.fila.editando.is_none();
    let qtd_prontos = app
      .analise
      .resultados
      .iter()
      .filter(|r| matches!(r.estado, crate::analise::EstadoAnalise::Pronto))
      .count();
    let qtd_erros = app
      .analise
      .resultados
      .iter()
      .filter(|r| matches!(r.estado, crate::analise::EstadoAnalise::Erro(_)))
      .count();

    widgets::card(ui, t, |ui| {
      ui.horizontal(|ui| {
        widgets::card_title(ui, t, "Resumo da saída", None);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          if app.estado.ocupado {
            widgets::status_pill(ui, t, "EXECUTANDO", Tone::Accent);
          } else if app.analise.pendentes() {
            widgets::status_pill(ui, t, "ANALISANDO", Tone::Warn);
          } else if !app.analise.resultados.is_empty() && qtd_erros > 0 && qtd_prontos == 0 {
            widgets::status_pill(ui, t, "ERRO", Tone::Bad);
          } else if qtd_erros > 0 {
            widgets::status_pill(ui, t, "PARCIAL", Tone::Warn);
          } else {
            widgets::status_pill(ui, t, "PRONTO", Tone::Good);
          }
        });
      });
      ui.add_space(12.0);

      // Prévia das mídias identificadas antes de entrar na fila
      let mut acao_remover = None;
      let mut acao_reanalisar = None;
      let mut acao_reanalisar_todas = false;
      let mut acao_toggle_detalhes = None;
      let mut acao_ajuste = None;
      let mut acao_limpar_ajuste = None;

      if app.analise.resultados.is_empty() && !urls.is_empty() && app.fila.editando.is_none() {
        widgets::hud_label(ui, t, "Prévia da mídia");
        ui.add_space(6.0);
        egui::Frame::new()
          .fill(t.sunken)
          .stroke(t.hairline())
          .corner_radius(CornerRadius::ZERO)
          .inner_margin(egui::Margin::same(10))
          .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
              ui.spinner();
              let texto = if urls.len() > 1 {
                format!("Preparando análise de {} URLs…", urls.len())
              } else {
                format!("Preparando análise de {}…", crate::queue::dominio(&urls[0]))
              };
              ui.label(
                egui::RichText::new(texto)
                  .font(FontId::new(11.5, fam_medium()))
                  .color(t.muted),
              );
            });
          });
        ui.add_space(12.0);
        widgets::divider(ui, t);
        ui.add_space(10.0);
      } else if !app.analise.resultados.is_empty() && app.fila.editando.is_none() {
        let total = app.analise.resultados.len();
        ui.horizontal(|ui| {
          widgets::hud_label(
            ui,
            t,
            &if total == 1 {
              "Prévia da mídia".to_string()
            } else {
              format!("Itens identificados ({total})")
            },
          );
          ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(
              ui,
              t,
              Icon::Refresh,
              false,
              22.0,
              "Reanalisar URLs (ignorar cache)",
            )
            .clicked()
            {
              acao_reanalisar_todas = true;
            }
          });
        });
        ui.add_space(6.0);

        if total == 1 {
          let r = &app.analise.resultados[0];
          let efetiva = app.analise.opcoes_efetivas(&r.url, &app.download);
          let nome_saida = app.analise.nome_saida(&r.url, &app.download);
          let expandido = app.analise.expandidos.contains(&r.url);
          let ajuste = app.analise.ajustes.get(&r.url);
          render_item_analise(
            ui,
            t,
            r,
            app.analise.miniatura.get(&r.url),
            app.analise.favicon.get(&r.url),
            &app.download,
            &efetiva,
            &nome_saida,
            expandido,
            ajuste,
            false,
            &mut acao_remover,
            &mut acao_reanalisar,
            &mut acao_toggle_detalhes,
            &mut acao_ajuste,
            &mut acao_limpar_ajuste,
          );
        } else {
          egui::ScrollArea::vertical()
            .id_salt("analise_preview_scroll")
            .max_height(320.0)
            .show(ui, |ui| {
              ui.spacing_mut().item_spacing.y = 6.0;
              for r in &app.analise.resultados {
                let efetiva = app.analise.opcoes_efetivas(&r.url, &app.download);
                let nome_saida = app.analise.nome_saida(&r.url, &app.download);
                let expandido = app.analise.expandidos.contains(&r.url);
                let ajuste = app.analise.ajustes.get(&r.url);
                render_item_analise(
                  ui,
                  t,
                  r,
                  app.analise.miniatura.get(&r.url),
                  app.analise.favicon.get(&r.url),
                  &app.download,
                  &efetiva,
                  &nome_saida,
                  expandido,
                  ajuste,
                  true,
                  &mut acao_remover,
                  &mut acao_reanalisar,
                  &mut acao_toggle_detalhes,
                  &mut acao_ajuste,
                  &mut acao_limpar_ajuste,
                );
              }
            });
          ui.add_space(6.0);
          ui.label(
            egui::RichText::new(format!(
              "{qtd_prontos} pronto(s) · {} em análise · {qtd_erros} erro(s)",
              app.analise.em_andamento
            ))
            .font(FontId::new(11.0, fam_medium()))
            .color(t.muted),
          );
        }
        ui.add_space(12.0);
        widgets::divider(ui, t);
        ui.add_space(10.0);
      }

      if acao_reanalisar_todas {
        app.analise.reanalisar_todas(
          &urls,
          app.dep_caminho(Dependencia::YtDlp).as_deref(),
          &app.cfg.comando_cookies(),
        );
      }
      if let Some(url) = acao_reanalisar {
        app.analise.reanalisar_url(
          &url,
          app.dep_caminho(Dependencia::YtDlp).as_deref(),
          &app.cfg.comando_cookies(),
        );
      }
      if let Some(url) = acao_toggle_detalhes
        && !app.analise.expandidos.insert(url.clone())
      {
        app.analise.expandidos.remove(&url);
      }
      if let Some((url, ajuste)) = acao_ajuste {
        if ajuste.tem_override() {
          app.analise.ajustes.insert(url, ajuste);
        } else {
          app.analise.ajustes.remove(&url);
        }
      }
      if let Some(url) = acao_limpar_ajuste {
        app.analise.ajustes.remove(&url);
      }
      if let Some(url) = acao_remover {
        app.analise.remover_url(&url);
        let restantes: Vec<String> = app
          .analise
          .resultados
          .iter()
          .map(|r| r.url.clone())
          .collect();
        app.url_texto = restantes.join("\n");
        app.download.url = restantes.first().cloned().unwrap_or_default();
      }

      let resumo_opcoes = if !modo_lote && urls.len() == 1 && app.fila.editando.is_none() {
        app.analise.opcoes_efetivas(&urls[0], &app.download)
      } else {
        app.download.clone()
      };

      widgets::hud_label(
        ui,
        t,
        if modo_lote {
          "Configurações padrão do conjunto"
        } else {
          "Configurações de saída"
        },
      );
      ui.add_space(6.0);

      let metodo_str = match resumo_opcoes.metodo {
        MetodoDownload::YtDlp => "Somente yt-dlp",
        MetodoDownload::YtDlpFfmpeg => "yt-dlp + FFmpeg",
        MetodoDownload::PerfilEditor => "Perfil de editor",
      };
      let formato_audio_original = resumo_opcoes.metodo == MetodoDownload::YtDlp
        && resumo_opcoes.modo_conteudo == ModoConteudo::Audio
        && resumo_opcoes.codec_audio == CodecAudio::Original;
      let cont_str = if formato_audio_original {
        "Original da fonte"
      } else {
        catalog::container(resumo_opcoes.container).rotulo
      };
      let video_label = if resumo_opcoes.metodo == MetodoDownload::YtDlp
        && resumo_opcoes.modo_conteudo == ModoConteudo::Video
      {
        "Vídeo (origem)"
      } else {
        "Vídeo"
      };
      let audio_label = if resumo_opcoes.metodo == MetodoDownload::YtDlp {
        "Áudio (origem)"
      } else {
        "Áudio"
      };
      let vid_str = if resumo_opcoes.modo_conteudo == ModoConteudo::Audio {
        "Desativado"
      } else {
        catalog::codec_video(resumo_opcoes.codec_video).rotulo
      };
      let aud_str = catalog::codec_audio(resumo_opcoes.codec_audio).rotulo;
      let res_str = if resumo_opcoes.modo_conteudo == ModoConteudo::Audio {
        "Somente áudio".into()
      } else {
        match resumo_opcoes.resolucao {
          EscolhaResolucao::Original => "Original".into(),
          EscolhaResolucao::Predefinida => catalog::RESOLUCOES
            .get(resumo_opcoes.indice_res as usize)
            .map(|r| r.rotulo.to_string())
            .unwrap_or_else(|| "Predefinida".into()),
          EscolhaResolucao::Personalizada => {
            format!("{}×{}", resumo_opcoes.largura, resumo_opcoes.altura)
          }
        }
      };
      let fps_str = if resumo_opcoes.modo_conteudo == ModoConteudo::Audio {
        "—".into()
      } else {
        match resumo_opcoes.fps {
          EscolhaFps::Original => "Original".into(),
          EscolhaFps::Personalizado => format!("{} fps", resumo_opcoes.fps_valor),
        }
      };
      let cookies_str = if app.cfg.usando_cookies() {
        "Ativo"
      } else {
        "Desativado"
      };

      widgets::kv_row(ui, t, "Método", metodo_str, false);
      ui.add_space(6.0);
      if resumo_opcoes.modo_perfil() {
        let f = resumo_opcoes.perfil_formato_ref();
        let a = resumo_opcoes.perfil_audio_ref();
        widgets::kv_row(ui, t, "Editor", &resumo_opcoes.perfil_editor_nome(), true);
        ui.add_space(6.0);
        widgets::kv_row(ui, t, "Formato do perfil", &f.caption, false);
        ui.add_space(6.0);
        widgets::kv_row(ui, t, "Áudio do perfil", a.caption, false);
        ui.add_space(6.0);
        widgets::kv_row(
          ui,
          t,
          "Extensão",
          &format!(".{}", resumo_opcoes.extensao_final()),
          false,
        );
      } else {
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
      }
      ui.add_space(6.0);
      widgets::kv_row(ui, t, "Cookies", cookies_str, app.cfg.usando_cookies());

      // Tamanhos (origem/final estimado) e estimativa de tempo.
      let (origem_bytes, origem_aprox, final_bytes, final_aprox, obs_tamanho, duracao_seg) = if !modo_lote && urls.len() == 1 {
        let url_analise = &urls[0];
        let meta = app.analise.resultado(url_analise).and_then(|r| r.meta.as_ref());
        let est = crate::analise::estimar_tamanhos(meta, &resumo_opcoes);
        let dur = meta.and_then(|m| m.duration);
        (est.origem_bytes, est.origem_aproximado, est.final_bytes, est.final_aproximado, est.observacao, dur)
      } else {
        let mut origem: u64 = 0;
        let mut origem_algum = false;
        let mut origem_aprox = false;
        let mut final_b: u64 = 0;
        let mut final_algum = false;
        let mut final_aprox = true;
        let mut dur_total: f64 = 0.0;
        let mut dur_algum = false;
        for r in &app.analise.resultados {
          if let Some(m) = r.meta.as_ref() {
            let est = crate::analise::estimar_tamanhos(Some(m), &app.analise.opcoes_efetivas(&r.url, &app.download));
            if let Some(b) = est.origem_bytes { origem = origem.saturating_add(b); origem_algum = true; origem_aprox |= est.origem_aproximado; }
            if let Some(b) = est.final_bytes { final_b = final_b.saturating_add(b); final_algum = true; final_aprox |= est.final_aproximado; }
            else { final_aprox = true; }
            if let Some(d) = m.duration { dur_total += d; dur_algum = true; }
          }
        }
        let obs = if !final_algum { "final varia (CRF/qualidade ou desconhecido)".to_string() } else if final_aprox { "estimativa parcial".to_string() } else { String::new() };
        (origem_algum.then_some(origem), origem_aprox, final_algum.then_some(final_b), final_aprox, obs, dur_algum.then_some(dur_total))
      };
      let fmt_t = |b: Option<u64>, ap: bool| -> String {
        match b {
          Some(v) if ap => format!("~{}", crate::imagens::formatar_tamanho(v)),
          Some(v) => crate::imagens::formatar_tamanho(v),
          None => "Desconhecido".into(),
        }
      };
      ui.add_space(6.0);
      widgets::kv_row(ui, t, "Tamanho de origem", &fmt_t(origem_bytes, origem_aprox), false);
      ui.add_space(6.0);
      widgets::kv_row(ui, t, "Tamanho final (estimado)", &fmt_t(final_bytes, final_aprox), final_bytes.is_some());
      if !obs_tamanho.is_empty() && final_bytes.is_none() {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(&obs_tamanho).weak().small());
      }
      if let Some(dur) = duracao_seg {
        if dur > 0.0 {
          ui.add_space(6.0);
          let dur_txt = andamento::formatar_eta(dur as u64);
          widgets::kv_row(ui, t, "Duração da mídia", &dur_txt, false);
        }
      }
      // Tempo restante/conclusão quando há download ativo.
      if app.estado.ocupado {
        if let Some(seg) = app.estado.andamento.restante_segundos {
          ui.add_space(6.0);
          let mut txt = format!("~{}", andamento::formatar_eta(seg));
          if let Some(hora) = andamento::hora_local_daqui(seg) {
            txt.push_str(&format!(" (termina às {hora})"));
          }
          widgets::kv_row(ui, t, "Tempo restante (atual)", &txt, true);
        } else if let (Some(fb), Some(bps)) = (final_bytes, app.estado.andamento.velocidade_bps) {
          if bps > 0.0 {
            let frac = app.estado.andamento.fracao.unwrap_or(0.0) as f64;
            let restante_bytes = (fb as f64 * (1.0 - frac)).max(0.0);
            let seg = (restante_bytes / bps) as u64;
            if seg > 0 {
              ui.add_space(6.0);
              let mut txt = format!("~{}", andamento::formatar_eta(seg));
              if let Some(hora) = andamento::hora_local_daqui(seg) { txt.push_str(&format!(" (termina às {hora})")); }
              widgets::kv_row(ui, t, "Tempo restante (estimado)", &txt, true);
            }
          }
        }
      }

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
        let total_urls = urls.len();
        let (habilitado, rotulo) = if total_urls == 0 {
          (false, "Adicionar à fila".to_string())
        } else if total_urls == 1 {
          (true, "Adicionar à fila".to_string())
        } else if qtd_prontos == total_urls {
          (true, format!("Adicionar todos ({qtd_prontos}) à fila"))
        } else if qtd_prontos > 0 {
          (
            true,
            format!("Adicionar prontos ({qtd_prontos}/{total_urls}) à fila"),
          )
        } else if app.analise.em_andamento > 0 {
          (false, "Aguardando identificação…".to_string())
        } else {
          (false, "Nenhuma URL identificada".to_string())
        };
        if ui
          .add_enabled_ui(habilitado, |ui| {
            widgets::full_button(ui, t, &rotulo, ButtonStyle::Primary, 38.0).clicked()
          })
          .inner
        {
          if total_urls > 1 {
            app.adicionar_urls_analisadas();
          } else {
            app.adicionar_a_fila();
          }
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
  let pasta_abrir = app.pipeline_pasta.clone();
  page_header(
    ui,
    t,
    "Media Pipeline",
    "Prepare vídeos e imagens em lote para migrar de editor sem retrabalho: formato certo, nomes preservados e sem sobrescrever.",
    |ui| {
      ui.spacing_mut().item_spacing.x = 8.0;
      if widgets::icon_button(ui, t, Icon::Folder, false, 30.0, "Abrir pasta de destino").clicked() {
        let _ = open::that(&pasta_abrir);
      }
      if widgets::icon_button(ui, t, Icon::Trash, false, 30.0, "Limpar lista").clicked() {
        app.pipeline_itens.clear();
        app.busca_pipeline.clear();
      }
      if widgets::action_button(ui, t, "+ Adicionar arquivos...", ButtonStyle::Primary, 152.0, 30.0).clicked()
        && let Some(lista) = rfd::FileDialog::new()
          .add_filter(
            "Mídia (vídeo e imagem)",
            &[
              "mp4","mkv","mov","webm","avi","m4v","mpg","mpeg","ts","m2ts","mts","wmv","flv","3gp","ogv","mxf",
              "png","jpg","jpeg","webp","bmp","tif","tiff","gif","avif","heic","heif","jxl","psd","psb","tga","ico","exr","hdr","dpx","svg","qoi","jp2","dds","ppm","pgm","pbm","pnm","pcx","xcf"
            ],
          )
          .pick_files()
      {
        for p in lista {
          if let Some(item) = crate::pipeline::ItemPipeline::novo(p.clone())
            && !app.pipeline_itens.iter().any(|i| i.caminho == item.caminho)
          {
            app.pipeline_itens.push(item);
          }
        }
      }
    },
  );

  app.download.harmonizar();

  let avail = ui.available_width();
  let two_col = avail >= 860.0;
  let gap = 16.0;
  let left_w = if two_col { (avail - gap) * 0.62 } else { avail };
  let right_w = if two_col { avail - gap - left_w } else { avail };
  let viewport_h = ui.ctx().screen_rect().height();
  let queue_h = if two_col { (viewport_h - 290.0).clamp(320.0, 680.0) } else { 380.0 };

  let draw_left = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      let total = app.pipeline_itens.len();
      let filtro_ativo = !app.busca_pipeline.trim().is_empty();
      let filtrados: Vec<usize> = app
        .pipeline_itens
        .iter()
        .enumerate()
        .filter(|(_, it)| {
          if !filtro_ativo { return true; }
          crate::imagens::corresponde_busca(&it.caminho, &app.busca_pipeline)
            || it.tipo.rotulo().to_ascii_lowercase().contains(&app.busca_pipeline.trim().to_ascii_lowercase())
        })
        .map(|(i, _)| i)
        .collect();
      let videos = app.pipeline_itens.iter().filter(|i| i.tipo == crate::pipeline::TipoMidiaPipeline::Video).count();
      let imagens = app.pipeline_itens.iter().filter(|i| i.tipo == crate::pipeline::TipoMidiaPipeline::Imagem).count();
      let selecionados = app.pipeline_itens.iter().filter(|i| i.selecionado).count();

      ui.horizontal(|ui| {
        widgets::card_title(ui, t, "Fila de mídia", None);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          ui.spacing_mut().item_spacing.x = 4.0;
          if botao_modo_grade(ui, t, "4x", app.modo_pipeline == crate::ModoVisao::Grade, 26.0, "Visualização em grade").clicked() {
            app.modo_pipeline = crate::ModoVisao::Grade;
          }
          if widgets::icon_button(ui, t, Icon::List, app.modo_pipeline == crate::ModoVisao::Lista, 26.0, "Visualização em lista").clicked() {
            app.modo_pipeline = crate::ModoVisao::Lista;
          }
          ui.add_space(6.0);
          let pill = if filtro_ativo { format!("{}/{total} ITENS", filtrados.len()) } else { format!("{total} ITENS") };
          widgets::status_pill(ui, t, &pill, if total == 0 { Tone::Neutral } else { Tone::Accent });
        });
      });

      ui.add_space(6.0);
      ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        widgets::status_pill(ui, t, &format!("{videos} vídeo(s)"), Tone::Neutral);
        widgets::status_pill(ui, t, &format!("{imagens} imagem(ns)"), Tone::Neutral);
        widgets::status_pill(ui, t, &format!("{selecionados} selecionado(s)"), if selecionados > 0 { Tone::Good } else { Tone::Warn });
        if total > 0 {
          ui.add_space(4.0);
          if widgets::action_button(ui, t, "Marcar tudo", ButtonStyle::Subtle, 80.0, 22.0).clicked() {
            for it in &mut app.pipeline_itens { it.selecionado = true; }
          }
          if widgets::action_button(ui, t, "Desmarcar", ButtonStyle::Subtle, 72.0, 22.0).clicked() {
            for it in &mut app.pipeline_itens { it.selecionado = false; }
          }
        }
      });

      ui.add_space(8.0);
      if total > 0 {
        ui.horizontal(|ui| {
          let tem_busca = !app.busca_pipeline.is_empty();
          let clear_w = if tem_busca { 30.0 } else { 0.0 };
          let input_w = (ui.available_width() - if tem_busca { clear_w + 6.0 } else { 0.0 }).max(120.0);
          ui.add_sized([input_w, 28.0], egui::TextEdit::singleline(&mut app.busca_pipeline).hint_text("Filtrar por nome, pasta ou tipo...").margin(egui::Margin::symmetric(10, 5)));
          if tem_busca && widgets::icon_button(ui, t, Icon::Close, false, 28.0, "Limpar busca").clicked() {
            app.busca_pipeline.clear();
          }
        });
        ui.add_space(8.0);
      }

      if total == 0 {
        let drop_h = queue_h.clamp(220.0, 340.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), drop_h), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, t.line_strong), StrokeKind::Inside);
        let video_rect = Rect::from_center_size(pos2(rect.center().x - 18.0, rect.center().y - 32.0), vec2(34.0, 34.0));
        let image_rect = Rect::from_center_size(pos2(rect.center().x + 18.0, rect.center().y - 20.0), vec2(30.0, 30.0));
        widgets::paint_icon(ui.painter(), video_rect, Icon::Video, t.faint);
        widgets::paint_icon(ui.painter(), image_rect, Icon::Image, t.faint);
        ui.painter().text(pos2(rect.center().x, rect.center().y + 10.0), Align2::CENTER_CENTER, "Arraste vídeos e imagens para esta janela", FontId::new(13.5, fam_semibold()), t.ink);
        ui.painter().text(pos2(rect.center().x, rect.center().y + 30.0), Align2::CENTER_CENTER, "ou clique em \"+ Adicionar arquivos...\" para montar o lote.", FontId::new(12.0, FontFamily::Proportional), t.muted);
        ui.painter().text(pos2(rect.center().x, rect.center().y + 50.0), Align2::CENTER_CENTER, "Os nomes originais são preservados e nada é sobrescrito.", FontId::new(11.0, FontFamily::Proportional), t.faint);
      } else if filtrados.is_empty() {
        egui::Frame::new().fill(t.sunken).stroke(t.hairline()).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::symmetric(14, 28)).show(ui, |ui| {
          ui.set_width(ui.available_width());
          ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("Nenhum arquivo corresponde à busca.").font(FontId::new(12.5, fam_medium())).color(t.muted));
            ui.add_space(6.0);
            if widgets::action_button(ui, t, "Limpar filtro", ButtonStyle::Secondary, 110.0, 26.0).clicked() { app.busca_pipeline.clear(); }
          });
        });
      } else {
        let mut remover: Option<usize> = None;
        let mut toggle: Option<usize> = None;
        let mut novo_formato_img: Option<(usize, Option<String>)> = None;
        let mut novo_formato_video: Option<(usize, Option<usize>, Option<usize>)> = None;
        let perfis = video_proc::perfis();
        let pidx = app.download.perfil_editor.min(perfis.len().saturating_sub(1));
        let perfil = &perfis[pidx];
        let formato_padrao_img = image_formats::normalizar_chave(&app.pipeline_formato_imagem);
        let formato_padrao_img_ext = image_formats::extensao_de(&formato_padrao_img).to_ascii_uppercase();

        egui::Frame::new().fill(t.sunken).stroke(t.hairline()).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
          ui.set_width(ui.available_width());
          egui::ScrollArea::vertical().id_salt("pipeline_queue_scroll").auto_shrink([false, false]).min_scrolled_height(queue_h).max_height(queue_h).show(ui, |ui| {
            let inner_w = (ui.available_width() - 8.0).max(160.0);
            let is_grid = app.modo_pipeline == crate::ModoVisao::Grade;
            let cols = if is_grid { if inner_w >= 560.0 { 4 } else if inner_w >= 400.0 { 3 } else if inner_w >= 260.0 { 2 } else { 1 } } else { 1 };

            if !is_grid {
              ui.spacing_mut().item_spacing.y = 8.0;
              for &idx in &filtrados {
                let item = &app.pipeline_itens[idx];
                let path = item.caminho.clone();
                let name = crate::pipeline::nome_arquivo(&path);
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
                let full_path = path.display().to_string();
                let is_video = item.tipo == crate::pipeline::TipoMidiaPipeline::Video;
                let selecionado = item.selecionado;
                let override_img = item.formato_imagem.clone();
                let override_vf = item.formato_video;
                let override_va = item.audio_video;

                egui::Frame::new().fill(if selecionado { t.surface } else { theme::tint(t.surface, 0.72) }).stroke(if selecionado { t.hairline() } else { Stroke::new(1.0_f32, t.line) }).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                  ui.set_width((inner_w - 20.0).max(120.0));
                  ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let thumb = vec2(72.0, 72.0);
                    if is_video {
                      let entrada_v = app.cache_videos_pipeline.obter(&path);
                      miniatura_video_pipeline(ui, t, entrada_v, thumb);
                    } else {
                      let entrada = app.cache_imagens.obter(&path);
                      miniatura_imagem_fila(ui, t, entrada, thumb, true);
                    }

                    ui.vertical(|ui| {
                      ui.spacing_mut().item_spacing.y = 5.0;
                      ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                          if widgets::icon_button(ui, t, Icon::Close, false, 24.0, "Remover da fila").clicked() { remover = Some(idx); }
                          ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let mut chk = selecionado;
                            if ui.checkbox(&mut chk, "").on_hover_text("Selecionar este arquivo para processamento").changed() { toggle = Some(idx); }
                            ui.add(egui::Label::new(egui::RichText::new(&name).font(FontId::new(13.0, fam_semibold())).color(if selecionado { t.ink_strong } else { t.muted })).truncate()).on_hover_text(&full_path);
                          });
                        });
                      });

                      ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        widgets::status_pill(ui, t, item.tipo.rotulo(), if is_video { Tone::Accent } else { Tone::Good });
                        widgets::status_pill(ui, t, if ext.is_empty() { "ARQ" } else { &ext }, Tone::Neutral);
                        ui.label(egui::RichText::new("->").font(FontId::new(13.0, fam_bold())).color(t.muted));

                        if is_video {
                          let mut sel_f: Option<usize> = override_vf;
                          let atual_f = sel_f.unwrap_or(app.download.perfil_formato.min(perfil.formatos.len().saturating_sub(1)));
                          let rotulo_f = perfil.formatos.get(atual_f).map(|f| f.caption.to_string()).unwrap_or_else(|| "Formato".into());
                          let texto = if sel_f.is_some() { rotulo_f.clone() } else { format!("{rotulo_f} (padrão)") };
                          egui::ComboBox::from_id_salt(("pl_vfmt", idx, &full_path))
                            .selected_text(egui::RichText::new(texto).font(FontId::new(11.0, fam_semibold())).color(if sel_f.is_some() { t.accent_ink } else { t.ink }))
                            .width(250.0)
                            .show_ui(ui, |ui| {
                              let pad = app.download.perfil_formato.min(perfil.formatos.len().saturating_sub(1));
                              let pad_label = perfil.formatos.get(pad).map(|f| f.caption).unwrap_or("Padrão");
                              ui.selectable_value(&mut sel_f, None, format!("Padrão do editor ({pad_label})"));
                              ui.separator();
                              for (fi, f) in perfil.formatos.iter().enumerate() { ui.selectable_value(&mut sel_f, Some(fi), f.caption); }
                            });
                          let mut sel_a: Option<usize> = override_va;
                          let f_ref = &perfil.formatos[atual_f.min(perfil.formatos.len().saturating_sub(1))];
                          if !f_ref.audios.is_empty() {
                            let atual_a = sel_a.unwrap_or(app.download.perfil_audio.min(f_ref.audios.len().saturating_sub(1)));
                            let rotulo_a = f_ref.audios.get(atual_a).map(|a| a.caption.to_string()).unwrap_or_else(|| "Áudio".into());
                            let texto_a = if sel_a.is_some() { rotulo_a.clone() } else { format!("{rotulo_a} (padrão)") };
                            egui::ComboBox::from_id_salt(("pl_vfmt_a", idx, &full_path))
                              .selected_text(egui::RichText::new(texto_a).font(FontId::new(11.0, fam_semibold())).color(if override_va.is_some() { t.accent_ink } else { t.ink }))
                              .width(210.0)
                              .show_ui(ui, |ui| {
                                let pad_a = app.download.perfil_audio.min(f_ref.audios.len().saturating_sub(1));
                                let pad_label = f_ref.audios.get(pad_a).map(|a| a.caption).unwrap_or("Padrão");
                                ui.selectable_value(&mut sel_a, None, format!("Padrão ({pad_label})"));
                                ui.separator();
                                for (ai, a) in f_ref.audios.iter().enumerate() { ui.selectable_value(&mut sel_a, Some(ai), a.caption); }
                              });
                          }
                          if sel_f != override_vf || sel_a != override_va { novo_formato_video = Some((idx, sel_f, sel_a)); }
                        } else {
                          let mut sel = override_img.clone();
                          let chave_eff = sel.as_deref().map(image_formats::normalizar_chave).unwrap_or_else(|| formato_padrao_img.clone());
                          let rotulo_eff = image_formats::extensao_de(&chave_eff).to_ascii_uppercase();
                          let texto = if sel.is_some() { rotulo_eff.clone() } else { format!("{formato_padrao_img_ext} (padrão)") };
                          egui::ComboBox::from_id_salt(("pl_ifmt", idx, &full_path))
                            .selected_text(egui::RichText::new(texto).font(FontId::new(11.0, fam_semibold())).color(if sel.is_some() { t.accent_ink } else { t.ink }))
                            .width(180.0)
                            .show_ui(ui, |ui| {
                              ui.selectable_value(&mut sel, None, format!("Padrão ({formato_padrao_img_ext})"));
                              ui.separator();
                              for f in image_formats::CATALOGO { ui.selectable_value(&mut sel, Some(f.chave.to_string()), format!("{} - {}", f.chave.to_ascii_uppercase(), f.rotulo)); }
                            });
                          if sel != override_img { novo_formato_img = Some((idx, sel)); }
                        }
                      });

                      let saida_nome = if is_video {
                        let fidx_eff = override_vf.unwrap_or(app.download.perfil_formato.min(perfil.formatos.len().saturating_sub(1)));
                        let f = &perfil.formatos[fidx_eff.min(perfil.formatos.len().saturating_sub(1))];
                        let aidx_eff = override_va.unwrap_or(app.download.perfil_audio.min(f.audios.len().saturating_sub(1)));
                        let a = f.audios.get(aidx_eff.min(f.audios.len().saturating_sub(1)));
                        let ext_out = if f.somente_audio { a.map(|x| if x.ext.is_empty() { f.ext.trim_start_matches('.').to_string() } else { x.ext.to_string() }).unwrap_or_else(|| f.ext.trim_start_matches('.').to_string()) } else { f.ext.trim_start_matches('.').to_string() };
                        crate::pipeline::caminho_saida_unico(&path, &app.pipeline_pasta, &ext_out).file_name().and_then(|n| n.to_str()).unwrap_or("saida").to_string()
                      } else {
                        let chave_eff = override_img.as_deref().map(image_formats::normalizar_chave).unwrap_or_else(|| formato_padrao_img.clone());
                        let ext_out = image_formats::extensao_de(&chave_eff);
                        crate::pipeline::caminho_saida_unico(&path, &app.pipeline_pasta, &ext_out).file_name().and_then(|n| n.to_str()).unwrap_or("saida").to_string()
                      };
                      ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.add(egui::Label::new(egui::RichText::new(format!("Saída: {saida_nome}")).font(FontId::new(11.0, FontFamily::Monospace)).color(t.accent_ink)).truncate());
                        if !selecionado { ui.label(egui::RichText::new("(não será processado)").font(FontId::new(10.5, FontFamily::Proportional)).color(t.faint)); }
                      });
                    });
                  });
                });
              }
            } else {
              let card_gap = 8.0;
              let card_w = ((inner_w - card_gap * (cols as f32 - 1.0)) / cols as f32).floor().max(110.0);
              let pad = 8.0;
              let thumb_side = (card_w - pad * 2.0 - 2.0).clamp(70.0, 220.0);
              ui.spacing_mut().item_spacing.y = card_gap;
              for row in filtrados.chunks(cols) {
                ui.horizontal_top(|ui| {
                  ui.spacing_mut().item_spacing.x = card_gap;
                  for &idx in row {
                    let item = &app.pipeline_itens[idx];
                    let path = item.caminho.clone();
                    let name = crate::pipeline::nome_arquivo(&path);
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
                    let is_video = item.tipo == crate::pipeline::TipoMidiaPipeline::Video;
                    let selecionado = item.selecionado;
                    egui::Frame::new().fill(if selecionado { t.surface } else { theme::tint(t.surface, 0.72) }).stroke(t.hairline()).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::same(pad as i8)).show(ui, |ui| {
                      ui.set_width((card_w - pad * 2.0 - 2.0).max(90.0));
                      ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;
                        if is_video {
                          let entrada_v = app.cache_videos_pipeline.obter(&path);
                          miniatura_video_pipeline(ui, t, entrada_v, vec2(thumb_side, thumb_side * 0.72));
                        } else {
                          let entrada = app.cache_imagens.obter(&path);
                          miniatura_imagem_fila(ui, t, entrada, vec2(thumb_side, thumb_side), true);
                        }
                        ui.horizontal(|ui| {
                          ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::icon_button(ui, t, Icon::Close, false, 20.0, "Remover").clicked() { remover = Some(idx); }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                              let mut chk = selecionado;
                              if ui.checkbox(&mut chk, "").on_hover_text("Selecionar para processamento").changed() { toggle = Some(idx); }
                              ui.add(egui::Label::new(egui::RichText::new(&name).font(FontId::new(11.5, fam_semibold())).color(if selecionado { t.ink_strong } else { t.muted })).truncate());
                            });
                          });
                        });
                        ui.horizontal_wrapped(|ui| {
                          ui.spacing_mut().item_spacing.x = 4.0;
                          widgets::status_pill(ui, t, item.tipo.rotulo(), if is_video { Tone::Accent } else { Tone::Good });
                          widgets::status_pill(ui, t, if ext.is_empty() { "ARQ" } else { &ext }, Tone::Neutral);
                        });
                      });
                    });
                  }
                });
              }
            }
          });
        });

        if let Some(i) = remover { if i < app.pipeline_itens.len() { app.pipeline_itens.remove(i); } }
        if let Some(i) = toggle { if let Some(it) = app.pipeline_itens.get_mut(i) { it.selecionado = !it.selecionado; } }
        if let Some((i, sel)) = novo_formato_img { if let Some(it) = app.pipeline_itens.get_mut(i) { it.formato_imagem = sel; } }
        if let Some((i, sf, sa)) = novo_formato_video { if let Some(it) = app.pipeline_itens.get_mut(i) { it.formato_video = sf; it.audio_video = sa; } }
      }
    });
  };

  let draw_right = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Destino do editor", Some("Escolha o editor. Os vídeos serão convertidos automaticamente para o perfil compatível."));
      ui.add_space(10.0);
      let perfis = video_proc::perfis();
      let editores: Vec<(usize, String)> = perfis.iter().enumerate().map(|(i, p)| (i, format!("{} - {}", p.nome, categoria_editor(p)))).collect();
      let editor_antes = app.download.perfil_editor;
      widgets::combo_field(ui, t, "pl_perfil_editor", "Editor de vídeo", &mut app.download.perfil_editor, &editores);
      if app.download.perfil_editor != editor_antes { app.download.perfil_formato = 0; app.download.perfil_audio = 0; }
      app.download.harmonizar();
      let p = &perfis[app.download.perfil_editor.min(perfis.len().saturating_sub(1))];
      ui.add_space(6.0);
      ui.label(egui::RichText::new(p.obs).font(FontId::new(11.5, FontFamily::Proportional)).color(t.muted));
      ui.add_space(4.0);
      ui.label(egui::RichText::new(nota_licenca_editor(p)).font(FontId::new(10.5, FontFamily::Proportional)).color(t.faint));
      ui.add_space(10.0);
      let formatos: Vec<(usize, String)> = p.formatos.iter().enumerate().map(|(i, f)| (i, f.caption.to_string())).collect();
      let formato_antes = app.download.perfil_formato;
      widgets::combo_field(ui, t, "pl_perfil_formato", "Formato do perfil (vídeo)", &mut app.download.perfil_formato, &formatos);
      if app.download.perfil_formato != formato_antes { app.download.perfil_audio = 0; }
      app.download.harmonizar();
      let f = &p.formatos[app.download.perfil_formato.min(p.formatos.len().saturating_sub(1))];
      if !f.audios.is_empty() {
        ui.add_space(8.0);
        let audios: Vec<(usize, String)> = f.audios.iter().enumerate().map(|(i, a)| (i, a.caption.to_string())).collect();
        widgets::combo_field(ui, t, "pl_perfil_audio", "Opção de áudio (vídeo)", &mut app.download.perfil_audio, &audios);
      }
      ui.add_space(10.0);
      ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        widgets::status_pill(ui, t, &format!("VÍDEO: .{}", f.ext.trim_start_matches('.')), Tone::Accent);
        widgets::status_pill(ui, t, categoria_editor(p), Tone::Neutral);
        if f.somente_audio { widgets::status_pill(ui, t, "SOMENTE ÁUDIO", Tone::Warn); }
      });
    });

    ui.add_space(12.0);

    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Imagens para o editor", Some("As imagens do lote serão convertidas para o formato padrão abaixo (ou para o formato individual do item)."));
      ui.add_space(8.0);
      ui.add_sized([ui.available_width(), 30.0], egui::TextEdit::singleline(&mut app.pipeline_busca_formato).hint_text("Filtrar formatos... (ex: png, tiff, webp)").margin(egui::Margin::symmetric(10, 6)));
      ui.add_space(8.0);
      let q = app.pipeline_busca_formato.trim().to_ascii_lowercase();
      let itens: Vec<(String, String)> = image_formats::CATALOGO.iter().filter(|f| q.is_empty() || f.chave.to_ascii_lowercase().contains(&q) || f.rotulo.to_ascii_lowercase().contains(&q) || f.grupo.to_ascii_lowercase().contains(&q)).map(|f| (f.chave.to_string(), format!("{} - {}", f.rotulo, f.grupo))).collect();
      widgets::combo_field(ui, t, "pl_img_fmt", "Formato padrão de imagem", &mut app.pipeline_formato_imagem, &itens);
      let info = image_formats::info(&app.pipeline_formato_imagem);
      ui.add_space(6.0);
      ui.horizontal(|ui| { widgets::status_pill(ui, t, info.grupo, Tone::Accent); });
      ui.add_space(4.0);
      ui.label(egui::RichText::new(info.observacao).font(FontId::new(12.0, FontFamily::Proportional)).color(t.muted));
      ui.add_space(8.0);
      widgets::toggle_switch(ui, t, &mut app.pipeline_limpar_metadados, "Remover metadados das imagens (-strip)");
    });

    ui.add_space(12.0);

    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Destino e execução", None);
      ui.add_space(8.0);
      widgets::hud_label(ui, t, "Pasta de destino");
      ui.add_space(3.0);
      ui.horizontal(|ui| {
        let btn_w = 94.0;
        let edit_w = (ui.available_width() - btn_w - 8.0).max(120.0);
        if ui.add_sized([edit_w, 30.0], egui::TextEdit::singleline(&mut app.pipeline_pasta_text).margin(egui::Margin::symmetric(10, 6))).changed() {
          app.pipeline_pasta = PathBuf::from(&app.pipeline_pasta_text);
        }
        if widgets::action_button(ui, t, "Procurar...", ButtonStyle::Secondary, btn_w, 30.0).clicked()
          && let Some(p) = rfd::FileDialog::new().pick_folder()
        {
          app.pipeline_pasta_text = p.to_string_lossy().into_owned();
          app.pipeline_pasta = p;
        }
      });
      ui.add_space(10.0);
      widgets::toggle_switch(ui, t, &mut app.pipeline_apenas_selecionados, "Processar apenas itens selecionados");
      ui.add_space(6.0);
      ui.label(egui::RichText::new("Os nomes originais são preservados. Se já existir um arquivo com o mesmo nome no destino, um sufixo numérico será adicionado automaticamente.").font(FontId::new(11.0, FontFamily::Proportional)).color(t.faint));
      ui.add_space(14.0);
      let alvo = app.pipeline_itens.iter().filter(|i| !app.pipeline_apenas_selecionados || i.selecionado).count();
      let pode = !app.estado.ocupado && alvo > 0;
      ui.add_enabled_ui(pode, |ui| {
        let label = if alvo > 0 { format!("Preparar {alvo} arquivo(s) para o editor") } else { "Preparar arquivos para o editor".into() };
        if widgets::full_button(ui, t, &label, ButtonStyle::Primary, 38.0).clicked() { app.iniciar_pipeline(); }
      });
      if app.estado.ocupado {
        ui.add_space(8.0);
        if widgets::full_button(ui, t, "Cancelar", ButtonStyle::Danger, 32.0).clicked() { app.estado.cancelar.store(true, Ordering::Relaxed); }
        ui.add_space(10.0);
        widgets::progress_bar(ui, t, app.estado.progresso, 6.0);
      }
    });

    ui.add_space(12.0);
    widgets::card_compact(ui, t, t.sunken, |ui| {
      ui.horizontal(|ui| {
        widgets::hud_label(ui, t, "Dependências");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          let ff = app.dep_localizada(Dependencia::Ffmpeg);
          let im = app.dep_localizada(Dependencia::ImageMagick);
          widgets::status_pill(ui, t, if im { "ImageMagick OK" } else { "ImageMagick FALTA" }, if im { Tone::Good } else { Tone::Bad });
          ui.add_space(6.0);
          widgets::status_pill(ui, t, if ff { "FFmpeg OK" } else { "FFmpeg FALTA" }, if ff { Tone::Good } else { Tone::Bad });
        });
      });
    });
  };

  if two_col {
    let col_h = ui.available_height().max(queue_h + 120.0);
    ui.horizontal_top(|ui| {
      ui.spacing_mut().item_spacing.x = gap;
      ui.allocate_ui_with_layout(vec2(left_w.max(240.0), col_h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(left_w.max(240.0)); draw_left(ui, app); });
      ui.allocate_ui_with_layout(vec2(right_w.max(220.0), col_h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(right_w.max(220.0)); draw_right(ui, app); });
    });
  } else {
    draw_left(ui, app);
    ui.add_space(14.0);
    draw_right(ui, app);
  }
}


fn miniatura_video_pipeline(
  ui: &mut Ui,
  t: &Tokens,
  entrada: Option<&crate::pipeline::EntradaVideo>,
  tamanho: egui::Vec2,
) {
  let (caixa, _) = ui.allocate_exact_size(tamanho, Sense::hover());
  ui.painter().rect_filled(caixa, CornerRadius::ZERO, t.control);
  ui.painter().rect_stroke(
    caixa,
    CornerRadius::ZERO,
    Stroke::new(1.0_f32, t.line),
    StrokeKind::Inside,
  );

  match entrada.map(|e| &e.miniatura) {
    Some(crate::pipeline::MiniaturaVideo::Pronta(tex)) => {
      let tw = tex.size()[0] as f32;
      let th = tex.size()[1] as f32;
      if tw > 0.0 && th > 0.0 {
        let escala = (caixa.width() / tw).min(caixa.height() / th);
        let desenhada = vec2((tw * escala).floor().max(1.0), (th * escala).floor().max(1.0));
        let imagem = Rect::from_center_size(caixa.center(), desenhada);
        ui.painter().image(
          tex.id(),
          imagem,
          Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
          Color32::WHITE,
        );
      }
      // badge de vídeo no canto
      let badge = Rect::from_min_size(pos2(caixa.min.x + 4.0, caixa.max.y - 18.0), vec2(28.0, 14.0));
      ui.painter().rect_filled(badge, CornerRadius::same(2), Color32::from_black_alpha(140));
      ui.painter().text(badge.center(), Align2::CENTER_CENTER, "VID", FontId::new(8.5, fam_bold()), Color32::WHITE);
    }
    Some(crate::pipeline::MiniaturaVideo::Carregando) => {
      ui.painter().rect_filled(caixa, CornerRadius::ZERO, theme::tint(t.control, 0.96));
      let inner = caixa.shrink2(vec2(caixa.width() * 0.18, caixa.height() * 0.30));
      ui.painter().rect_filled(inner, CornerRadius::ZERO, theme::tint(t.sunken, 0.9));
      ui.painter().text(
        pos2(caixa.center().x, caixa.center().y + 10.0),
        Align2::CENTER_CENTER,
        "gerando preview…",
        FontId::new(9.0, FontFamily::Proportional),
        t.muted,
      );
      let icon = Rect::from_center_size(pos2(caixa.center().x, caixa.center().y - 8.0), vec2(22.0, 22.0));
      widgets::paint_icon(ui.painter(), icon, Icon::Video, t.muted);
    }
    _ => {
      let icon = Rect::from_center_size(caixa.center(), vec2((tamanho.x * 0.38).clamp(18.0, 30.0), (tamanho.x * 0.38).clamp(18.0, 30.0)));
      widgets::paint_icon(ui.painter(), icon, Icon::Video, t.accent_ink);
      ui.painter().text(
        pos2(caixa.center().x, caixa.max.y - 10.0),
        Align2::CENTER_CENTER,
        "sem preview",
        FontId::new(9.0, FontFamily::Proportional),
        t.faint,
      );
    }
  }
}
fn miniatura_imagem_fila(
  ui: &mut Ui,
  t: &Tokens,
  entrada: Option<&crate::imagens::EntradaImagem>,
  tamanho: egui::Vec2,
  compacto: bool,
) {
  // Reserva fixa: o slot ocupa sempre o mesmo espaço, independente do estado da miniatura.
  let (caixa, _) = ui.allocate_exact_size(tamanho, Sense::hover());
  let painter = ui.painter_at(caixa);
  painter.rect_filled(caixa, CornerRadius::ZERO, t.control);
  painter.rect_stroke(
    caixa,
    CornerRadius::ZERO,
    Stroke::new(1.0_f32, t.line),
    StrokeKind::Inside,
  );

  match entrada.map(|e| &e.miniatura) {
    Some(crate::imagens::Miniatura::Pronta(tex)) => {
      let orig = tex.size_vec2();
      if orig.x > 0.0 && orig.y > 0.0 {
        let escala = ((tamanho.x - 4.0) / orig.x).min((tamanho.y - 4.0) / orig.y).max(0.0);
        let destino = Rect::from_center_size(caixa.center(), orig * escala);
        painter.image(tex.id(), destino, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
      } else {
        paint_fallback_miniatura(&painter, caixa, t, tamanho, compacto, "Sem prévia");
      }
    }
    Some(crate::imagens::Miniatura::Carregando) => {
      // Estado vazio estável: mantém o slot alinhado sem spinner de layout.
      let centro = caixa.center();
      let r = (tamanho.x.min(tamanho.y) * 0.12).clamp(4.0, 7.0);
      for i in 0..3 {
        let dx = (i as f32 - 1.0) * (r * 2.4);
        let alpha = [90u8, 150u8, 210u8][i];
        painter.circle_filled(pos2(centro.x + dx, centro.y), r, Color32::from_rgba_unmultiplied(t.faint.r(), t.faint.g(), t.faint.b(), alpha));
      }
      if !compacto && tamanho.y >= 64.0 {
        painter.text(
          pos2(centro.x, centro.y + r + 10.0),
          Align2::CENTER_CENTER,
          "Carregando",
          FontId::new(10.0, fam_medium()),
          t.faint,
        );
      }
    }
    _ => {
      paint_fallback_miniatura(&painter, caixa, t, tamanho, compacto, "Sem prévia");
    }
  }
}

fn paint_fallback_miniatura(
  painter: &egui::Painter,
  caixa: Rect,
  t: &Tokens,
  tamanho: egui::Vec2,
  compacto: bool,
  rotulo: &str,
) {
  let centro = caixa.center();
  let icone_tam = vec2(
    (tamanho.x * 0.34).clamp(16.0, 30.0),
    (tamanho.y * 0.34).clamp(16.0, 30.0),
  );
  let desloc_y = if !compacto && tamanho.y >= 64.0 { 8.0 } else { 0.0 };
  let icone = Rect::from_center_size(pos2(centro.x, centro.y - desloc_y), icone_tam);
  widgets::paint_icon(painter, icone, Icon::Image, t.faint);
  if !compacto && tamanho.y >= 64.0 {
    painter.text(
      pos2(centro.x, icone.bottom() + 10.0),
      Align2::CENTER_CENTER,
      rotulo,
      FontId::new(10.5, fam_medium()),
      t.faint,
    );
  }
}

fn botao_modo_grade(
  ui: &mut Ui,
  t: &Tokens,
  label: &str,
  active: bool,
  size: f32,
  tooltip: &str,
) -> egui::Response {
  let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
  let hovered = resp.hovered();
  let fill = if active {
    t.segment_selected
  } else if hovered {
    t.hover
  } else {
    t.surface
  };
  let border = if active {
    t.line_strong
  } else if hovered {
    t.hover_border
  } else {
    t.line
  };
  let fg = if active {
    t.accent_ink
  } else if hovered {
    t.ink_strong
  } else {
    t.muted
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
  ui.painter().text(
    rect.center(),
    Align2::CENTER_CENTER,
    label,
    FontId::new(11.0, fam_bold()),
    fg,
  );
  if hovered {
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
  }
  resp.on_hover_text(tooltip)
}

fn view_imagens(app: &mut App, ui: &mut Ui, t: &Tokens) {
  let pasta_abrir = app.pasta_imagem.clone();
  page_header(
    ui,
    t,
    "Image Processor",
    "Conversão em lote via ImageMagick com 142 formatos de saída e suporte a arrastar e soltar.",
    |ui| {
      ui.spacing_mut().item_spacing.x = 8.0;
      if widgets::icon_button(ui, t, Icon::Folder, false, 30.0, "Abrir pasta de destino").clicked()
      {
        let _ = open::that(&pasta_abrir);
      }
      if widgets::icon_button(ui, t, Icon::Trash, false, 30.0, "Limpar lista").clicked() {
        app.caminhos_imagem.clear();
        app.formatos_imagem_item.clear();
        app.busca_imagem_fila.clear();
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
        for p in lista {
          if !app.caminhos_imagem.contains(&p) {
            app.caminhos_imagem.push(p);
          }
        }
      }
    },
  );

  let avail = ui.available_width();
  let two_col = avail >= 860.0;
  let gap = 16.0;
  let left_w = if two_col { (avail - gap) * 0.62 } else { avail };
  let right_w = if two_col { avail - gap - left_w } else { avail };
  let viewport_h = ui.ctx().screen_rect().height();
  let queue_h = if two_col {
    (viewport_h - 290.0).clamp(320.0, 680.0)
  } else {
    380.0
  };

  let draw_left = |ui: &mut Ui, app: &mut App| {
    widgets::card(ui, t, |ui| {
      let total = app.caminhos_imagem.len();
      let filtro_ativo = !app.busca_imagem_fila.trim().is_empty();
      let filtrados: Vec<(usize, PathBuf)> = app
        .caminhos_imagem
        .iter()
        .enumerate()
        .filter(|(_, p)| crate::imagens::corresponde_busca(p, &app.busca_imagem_fila))
        .map(|(i, p)| (i, p.clone()))
        .collect();

      ui.horizontal(|ui| {
        widgets::card_title(ui, t, "Fila de arquivos", None);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          ui.spacing_mut().item_spacing.x = 4.0;
          if botao_modo_grade(
            ui,
            t,
            "4×",
            app.modo_imagens == crate::imagens::ModoImagens::Grade4,
            26.0,
            "Grade com 4 colunas (adaptativa)",
          )
          .clicked()
          {
            app.modo_imagens = crate::imagens::ModoImagens::Grade4;
          }
          if botao_modo_grade(
            ui,
            t,
            "2×",
            app.modo_imagens == crate::imagens::ModoImagens::Grade2,
            26.0,
            "Grade com 2 colunas (adaptativa)",
          )
          .clicked()
          {
            app.modo_imagens = crate::imagens::ModoImagens::Grade2;
          }
          if widgets::icon_button(
            ui,
            t,
            Icon::List,
            app.modo_imagens == crate::imagens::ModoImagens::Lista,
            26.0,
            "Visualização em lista",
          )
          .clicked()
          {
            app.modo_imagens = crate::imagens::ModoImagens::Lista;
          }
          ui.add_space(6.0);
          let pill_txt = if filtro_ativo {
            format!("{}/{total} ARQ.", filtrados.len())
          } else {
            format!("{total} ARQUIVO(S)")
          };
          widgets::status_pill(
            ui,
            t,
            &pill_txt,
            if total == 0 {
              Tone::Neutral
            } else {
              Tone::Accent
            },
          );
        });
      });

      ui.add_space(8.0);

      if total > 0 {
        ui.horizontal(|ui| {
          let tem_busca = !app.busca_imagem_fila.is_empty();
          let clear_w = if tem_busca { 30.0 } else { 0.0 };
          let input_w = (ui.available_width() - if tem_busca { clear_w + 6.0 } else { 0.0 }).max(120.0);
          ui.add_sized(
            [input_w, 28.0],
            egui::TextEdit::singleline(&mut app.busca_imagem_fila)
              .hint_text("Filtrar arquivos na fila… (nome, formato ou pasta)")
              .margin(egui::Margin::symmetric(10, 5)),
          );
          if tem_busca
            && widgets::icon_button(ui, t, Icon::Close, false, 28.0, "Limpar busca").clicked()
          {
            app.busca_imagem_fila.clear();
          }
        });
        ui.add_space(8.0);
      }

      if app.caminhos_imagem.is_empty() {
        let drop_h = queue_h.clamp(220.0, 340.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), drop_h), Sense::hover());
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
      } else if filtrados.is_empty() {
        egui::Frame::new()
          .fill(t.sunken)
          .stroke(t.hairline())
          .corner_radius(CornerRadius::ZERO)
          .inner_margin(egui::Margin::symmetric(14, 28))
          .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
              ui.label(
                egui::RichText::new("Nenhum arquivo corresponde à busca.")
                  .font(FontId::new(12.5, fam_medium()))
                  .color(t.muted),
              );
              ui.add_space(6.0);
              if widgets::action_button(ui, t, "Limpar filtro", ButtonStyle::Secondary, 110.0, 26.0)
                .clicked()
              {
                app.busca_imagem_fila.clear();
              }
            });
          });
      } else {
        let mut remover: Option<usize> = None;
        egui::Frame::new()
          .fill(t.sunken)
          .stroke(t.hairline())
          .corner_radius(CornerRadius::ZERO)
          .inner_margin(egui::Margin::same(8))
          .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
              .id_salt("img_queue_scroll")
              .auto_shrink([false, false])
              .min_scrolled_height(queue_h)
              .max_height(queue_h)
              .show(ui, |ui| {
                let inner_w = (ui.available_width() - 8.0).max(160.0);
                let modo = app.modo_imagens;
                let cols = modo.colunas(inner_w);

                let formato_padrao_chave = image_formats::normalizar_chave(&app.formato_imagem);
                let formato_padrao_ext = image_formats::extensao_de(&formato_padrao_chave);
                let formato_padrao_rotulo = formato_padrao_ext.to_ascii_uppercase();
                let mut novo_override: Option<(PathBuf, Option<String>)> = None;

                if modo == crate::imagens::ModoImagens::Lista {
                  ui.spacing_mut().item_spacing.y = 8.0;
                  for (orig_idx, path) in &filtrados {
                    let name = path
                      .file_name()
                      .and_then(|n| n.to_str())
                      .unwrap_or("arquivo");
                    let ext = path
                      .extension()
                      .and_then(|e| e.to_str())
                      .unwrap_or("")
                      .to_uppercase();
                    let entrada = app.cache_imagens.obter(path);
                    let meta = crate::imagens::resumo_meta(entrada);
                    let full_path = path.display().to_string();

                    let override_atual = app.formatos_imagem_item.get(path).cloned();
                    let tem_override = override_atual.is_some();
                    let chave_efetiva = override_atual
                      .as_deref()
                      .map(image_formats::normalizar_chave)
                      .unwrap_or_else(|| formato_padrao_chave.clone());
                    let ext_efetiva = image_formats::extensao_de(&chave_efetiva);
                    let rotulo_efetivo = ext_efetiva.to_ascii_uppercase();
                    let nome_previsto =
                      crate::imagens::nome_saida_previsto(path, &app.pasta_imagem, &ext_efetiva);

                    egui::Frame::new()
                      .fill(t.surface)
                      .stroke(if tem_override {
                        Stroke::new(1.0_f32, theme::tint(t.accent, 0.55))
                      } else {
                        t.hairline()
                      })
                      .corner_radius(CornerRadius::ZERO)
                      .inner_margin(egui::Margin::same(10))
                      .show(ui, |ui| {
                        ui.set_width((inner_w - 20.0).max(120.0));
                        ui.horizontal_top(|ui| {
                          ui.spacing_mut().item_spacing.x = 12.0;
                          miniatura_imagem_fila(ui, t, entrada, vec2(72.0, 72.0), true);
                          ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            // Linha 1: nome do arquivo + remover
                            ui.horizontal(|ui| {
                              ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                  if widgets::icon_button(
                                    ui,
                                    t,
                                    Icon::Close,
                                    false,
                                    24.0,
                                    "Remover da fila",
                                  )
                                  .clicked()
                                  {
                                    remover = Some(*orig_idx);
                                  }
                                  ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                      ui.add(
                                        egui::Label::new(
                                          egui::RichText::new(name)
                                            .font(FontId::new(13.0, fam_semibold()))
                                            .color(t.ink_strong),
                                        )
                                        .truncate(),
                                      )
                                      .on_hover_text(&full_path);
                                    },
                                  );
                                },
                              );
                            });

                            // Linha 2: [ORIGEM] → [Seletor de formato destino] + metadados
                            ui.horizontal_wrapped(|ui| {
                              ui.spacing_mut().item_spacing.x = 6.0;
                              widgets::status_pill(
                                ui,
                                t,
                                if ext.is_empty() { "IMG" } else { &ext },
                                Tone::Neutral,
                              );
                              ui.label(
                                egui::RichText::new("→")
                                  .font(FontId::new(13.0, fam_bold()))
                                  .color(if tem_override {
                                    t.accent_ink
                                  } else {
                                    t.muted
                                  }),
                              );

                              let mut sel = override_atual.clone();
                              let texto_combo = if tem_override {
                                rotulo_efetivo.clone()
                              } else {
                                format!("{formato_padrao_rotulo} (padrão)")
                              };
                              egui::ComboBox::from_id_salt(("img_item_fmt", path))
                                .selected_text(
                                  egui::RichText::new(texto_combo)
                                    .font(FontId::new(11.0, fam_semibold()))
                                    .color(if tem_override {
                                      t.accent_ink
                                    } else {
                                      t.ink
                                    }),
                                )
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                  ui.selectable_value(
                                    &mut sel,
                                    None,
                                    format!("Padrão ({formato_padrao_rotulo})"),
                                  );
                                  ui.separator();
                                  for f in image_formats::CATALOGO {
                                    ui.selectable_value(
                                      &mut sel,
                                      Some(f.chave.to_string()),
                                      format!(
                                        "{} · {}",
                                        f.chave.to_ascii_uppercase(),
                                        f.rotulo
                                      ),
                                    );
                                  }
                                });
                              if sel != override_atual {
                                novo_override = Some((path.clone(), sel));
                              }

                              if tem_override {
                                widgets::status_pill(ui, t, "INDIVIDUAL", Tone::Accent);
                              }
                            });

                            // Linha 3: prévia do arquivo após conversão + metadados da origem
                            ui.horizontal_wrapped(|ui| {
                              ui.spacing_mut().item_spacing.x = 8.0;
                              ui.add(
                                egui::Label::new(
                                  egui::RichText::new(format!("Saída: {nome_previsto}"))
                                    .font(FontId::new(11.0, FontFamily::Monospace))
                                    .color(t.accent_ink),
                                )
                                .truncate(),
                              )
                              .on_hover_text(
                                crate::imagens::caminho_saida(
                                  path,
                                  &app.pasta_imagem,
                                  &ext_efetiva,
                                )
                                .display()
                                .to_string(),
                              );
                              let mut extras = Vec::new();
                              if !meta.is_empty() {
                                extras.push(meta.clone());
                              }
                              if app.imagem.redimensionar
                                && (app.imagem.largura > 0 || app.imagem.altura > 0)
                              {
                                extras.push(format!(
                                  "redim. {}×{}",
                                  app.imagem.largura, app.imagem.altura
                                ));
                              }
                              if !extras.is_empty() {
                                ui.label(
                                  egui::RichText::new(extras.join(" · "))
                                    .font(FontId::new(10.5, FontFamily::Monospace))
                                    .color(t.faint),
                                );
                              }
                            });
                          });
                        });
                      });
                  }
                } else {
                  let card_gap = 8.0;
                  let card_w = ((inner_w - card_gap * (cols as f32 - 1.0)) / cols as f32)
                    .floor()
                    .max(96.0);
                  let compacto = cols >= 4 || card_w < 170.0;
                  let pad = if compacto { 6.0 } else { 8.0 };
                  let thumb_side = (card_w - pad * 2.0 - 2.0).clamp(64.0, 340.0);

                  ui.spacing_mut().item_spacing.y = card_gap;
                  for row in filtrados.chunks(cols) {
                    ui.horizontal_top(|ui| {
                      ui.spacing_mut().item_spacing.x = card_gap;
                      for (orig_idx, path) in row {
                        let name = path
                          .file_name()
                          .and_then(|n| n.to_str())
                          .unwrap_or("arquivo");
                        let ext = path
                          .extension()
                          .and_then(|e| e.to_str())
                          .unwrap_or("")
                          .to_uppercase();
                        let entrada = app.cache_imagens.obter(path);
                        let meta = crate::imagens::resumo_meta(entrada);
                        let full_path = path.display().to_string();
                        let override_atual = app.formatos_imagem_item.get(path);
                        let tem_override = override_atual.is_some();
                        let chave_efetiva = override_atual
                          .map(|s| image_formats::normalizar_chave(s))
                          .unwrap_or_else(|| formato_padrao_chave.clone());
                        let rotulo_efetivo =
                          image_formats::extensao_de(&chave_efetiva).to_ascii_uppercase();

                        egui::Frame::new()
                          .fill(t.surface)
                          .stroke(if tem_override {
                            Stroke::new(1.0_f32, theme::tint(t.accent, 0.55))
                          } else {
                            t.hairline()
                          })
                          .corner_radius(CornerRadius::ZERO)
                          .inner_margin(egui::Margin::same(pad as i8))
                          .show(ui, |ui| {
                            ui.set_width((card_w - pad * 2.0 - 2.0).max(76.0));
                            ui.vertical(|ui| {
                              ui.spacing_mut().item_spacing.y = 5.0;
                              miniatura_imagem_fila(
                                ui,
                                t,
                                entrada,
                                vec2(thumb_side, thumb_side),
                                compacto,
                              );
                              ui.horizontal(|ui| {
                                ui.with_layout(
                                  egui::Layout::right_to_left(egui::Align::Center),
                                  |ui| {
                                    if widgets::icon_button(
                                      ui,
                                      t,
                                      Icon::Close,
                                      false,
                                      20.0,
                                      "Remover da fila",
                                    )
                                    .clicked()
                                    {
                                      remover = Some(*orig_idx);
                                    }
                                    ui.with_layout(
                                      egui::Layout::left_to_right(egui::Align::Center),
                                      |ui| {
                                        ui.add(
                                          egui::Label::new(
                                            egui::RichText::new(name)
                                              .font(FontId::new(
                                                if compacto { 11.0 } else { 12.0 },
                                                fam_semibold(),
                                              ))
                                              .color(t.ink_strong),
                                          )
                                          .truncate(),
                                        )
                                        .on_hover_text(&full_path);
                                      },
                                    );
                                  },
                                );
                              });
                              ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                widgets::status_pill(
                                  ui,
                                  t,
                                  if ext.is_empty() { "IMG" } else { &ext },
                                  Tone::Neutral,
                                );
                                ui.label(
                                  egui::RichText::new("→")
                                    .font(FontId::new(11.0, fam_bold()))
                                    .color(if tem_override {
                                      t.accent_ink
                                    } else {
                                      t.muted
                                    }),
                                );
                                widgets::status_pill(
                                  ui,
                                  t,
                                  &rotulo_efetivo,
                                  if tem_override {
                                    Tone::Accent
                                  } else {
                                    Tone::Good
                                  },
                                );
                                if !compacto && !meta.is_empty() {
                                  ui.add(
                                    egui::Label::new(
                                      egui::RichText::new(meta)
                                        .font(FontId::new(10.5, FontFamily::Monospace))
                                        .color(t.faint),
                                    )
                                    .truncate(),
                                  );
                                }
                              });
                            });
                          });
                      }
                    });
                  }
                }
                if let Some((path, opt)) = novo_override {
                  match opt {
                    Some(fmt) => {
                      app.formatos_imagem_item.insert(path, fmt);
                    }
                    None => {
                      app.formatos_imagem_item.remove(&path);
                    }
                  }
                }
              });
          });
        if let Some(i) = remover {
          let removido = app.caminhos_imagem.remove(i);
          app.formatos_imagem_item.remove(&removido);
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

      ui.add_space(10.0);
      widgets::divider(ui, t);
      ui.add_space(8.0);
      widgets::hud_label(ui, t, "Pasta de destino");
      ui.add_space(3.0);
      ui.horizontal(|ui| {
        let btn_w = 94.0;
        let edit_w = (ui.available_width() - btn_w - 8.0).max(120.0);
        if ui
          .add_sized(
            [edit_w, 30.0],
            egui::TextEdit::singleline(&mut app.pasta_imagem_text)
              .margin(egui::Margin::symmetric(10, 6)),
          )
          .changed()
        {
          app.pasta_imagem = PathBuf::from(&app.pasta_imagem_text);
        }
        if widgets::action_button(ui, t, "Procurar…", ButtonStyle::Secondary, btn_w, 30.0).clicked()
          && let Some(p) = rfd::FileDialog::new().pick_folder()
        {
          app.pasta_imagem_text = p.to_string_lossy().into_owned();
          app.pasta_imagem = p;
        }
      });
    });

    ui.add_space(10.0);

    widgets::card(ui, t, |ui| {
      widgets::card_title(ui, t, "Ajustes de conversão", None);
      ui.add_space(6.0);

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

      ui.add_space(6.0);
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

      ui.add_space(8.0);
      widgets::divider(ui, t);
      ui.add_space(8.0);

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
    let col_h = ui.available_height().max(queue_h + 120.0);
    ui.horizontal_top(|ui| {
      ui.spacing_mut().item_spacing.x = gap;
      ui.allocate_ui_with_layout(
        vec2(left_w.max(240.0), col_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(left_w.max(240.0));
          draw_left(ui, app);
        },
      );
      ui.allocate_ui_with_layout(
        vec2(right_w.max(220.0), col_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
          ui.set_width(right_w.max(220.0));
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
  let localizadas = app
    .deps_snapshot
    .iter()
    .filter(|s| s.caminho.is_some())
    .count();
  let total = app.deps_snapshot.len();
  let (rotulo, tom) = if app.verificando_deps {
    ("VERIFICANDO", Tone::Neutral)
  } else if localizadas == total {
    ("TODAS LOCALIZADAS", Tone::Good)
  } else {
    ("FALTAM FERRAMENTAS", Tone::Warn)
  };
  ui.horizontal(|ui| {
    ui.spacing_mut().item_spacing.x = 10.0;
    widgets::hud_label(ui, t, "Diagnóstico de dependências");
    widgets::status_pill(ui, t, &format!("{localizadas}/{total} localizadas · {rotulo}"), tom);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
      ui.spacing_mut().item_spacing.x = 8.0;
      if widgets::action_button(ui, t, "Recolher", ButtonStyle::Secondary, 88.0, 28.0).clicked() {
        app.deps_detalhes = [false; 4];
      }
      if widgets::action_button(ui, t, "Expandir todas", ButtonStyle::Secondary, 118.0, 28.0).clicked() {
        app.deps_detalhes = [true; 4];
      }
    });
  });
  ui.add_space(8.0);

  // Tabela de diagnóstico com grade fixa e expansão alinhada (estilo ArtCraft)
  let row_pad_x = 16.0_f32;
  let gutter = 16.0_f32;
  let col_chevron = 24.0_f32;
  let col_tool = 132.0_f32;
  let col_status = 96.0_f32;
  let header_h = 34.0_f32;
  let row_h = 44.0_f32;

  let outer = egui::Frame::new()
    .fill(t.surface)
    .corner_radius(CornerRadius::ZERO)
    .show(ui, |ui| {
      ui.spacing_mut().item_spacing.y = 0.0;
      let table_w = ui.available_width().max(480.0);
      ui.set_width(table_w);

      let inner_w = (table_w - row_pad_x * 2.0).max(200.0);
      let fixed_cols = col_chevron + col_tool + col_status + gutter * 4.0;
      let flex_w = (inner_w - fixed_cols).max(180.0);
      let col_version = (flex_w * 0.34).clamp(160.0, 290.0);
      let col_path = (flex_w - col_version).max(120.0);

      let x_chevron = row_pad_x;
      let x_tool = x_chevron + col_chevron + gutter;
      let x_status = x_tool + col_tool + gutter;
      let x_version = x_status + col_status + gutter;
      let x_path = x_version + col_version + gutter;

      let cell_rect = |row_rect: Rect, x_off: f32, width: f32| -> Rect {
        Rect::from_min_size(
          pos2(row_rect.left() + x_off, row_rect.top()),
          vec2(width, row_rect.height()),
        )
      };

      let paint_header_cell = |ui: &mut Ui, rect: Rect, texto: &str| {
        ui.painter().text(
          pos2(rect.left(), rect.center().y),
          Align2::LEFT_CENTER,
          texto.to_uppercase(),
          FontId::new(10.5, fam_semibold()),
          t.faint,
        );
      };

      // Cabeçalho em largura total
      let (header_rect, _) = ui.allocate_exact_size(vec2(table_w, header_h), Sense::hover());
      ui.painter()
        .rect_filled(header_rect, CornerRadius::ZERO, t.table_header);
      paint_header_cell(ui, cell_rect(header_rect, x_tool, col_tool), "Ferramenta");
      paint_header_cell(ui, cell_rect(header_rect, x_status, col_status), "Status");
      paint_header_cell(ui, cell_rect(header_rect, x_version, col_version), "Versão");
      paint_header_cell(ui, cell_rect(header_rect, x_path, col_path), "Caminho");

      ui.painter().line_segment(
        [
          pos2(header_rect.left(), header_rect.bottom() - 0.5),
          pos2(header_rect.right(), header_rect.bottom() - 0.5),
        ],
        Stroke::new(1.0_f32, t.line),
      );

      let total_deps = app.deps_snapshot.len();
      for i in 0..total_deps {
        let snap = app.deps_snapshot[i].clone();
        let idx = snap.dep as usize;
        let encontrada = snap.caminho.is_some();
        let expandido = app.deps_detalhes[idx];

        let (row_rect, row_resp) = ui.allocate_exact_size(vec2(table_w, row_h), Sense::click());
        let row_hovered = row_resp.hovered();

        if row_hovered {
          ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
          ui.painter().rect_filled(
            row_rect,
            CornerRadius::ZERO,
            theme::tint(t.hover, if t.dark { 0.65 } else { 0.75 }),
          );
        } else if expandido {
          ui.painter().rect_filled(
            row_rect,
            CornerRadius::ZERO,
            theme::tint(t.selected, if t.dark { 0.55 } else { 0.40 }),
          );
        }

        if row_resp.has_focus() {
          ui.painter().rect_stroke(
            row_rect.shrink(1.0),
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, t.accent),
            StrokeKind::Inside,
          );
        }

        // Indicador de expansão alinhado na coluna fixa do chevron
        let chev_col = cell_rect(row_rect, x_chevron, col_chevron);
        let chev_box = Rect::from_center_size(chev_col.center(), vec2(22.0, 22.0));
        ui.painter().rect_filled(
          chev_box,
          CornerRadius::ZERO,
          if expandido {
            t.segment_selected
          } else if row_hovered {
            t.hover
          } else {
            t.control
          },
        );
        ui.painter().rect_stroke(
          chev_box,
          CornerRadius::ZERO,
          Stroke::new(
            1.0_f32,
            if expandido || row_hovered {
              t.line_strong
            } else {
              t.line
            },
          ),
          StrokeKind::Inside,
        );
        if expandido {
          widgets::paint_underline(ui.painter(), chev_box, t.accent);
        }
        let seta = if expandido {
          Icon::ChevronUp
        } else {
          Icon::ChevronDown
        };
        let chev_fg = if expandido {
          t.accent_ink
        } else if row_hovered {
          t.ink_strong
        } else {
          t.muted
        };
        widgets::paint_icon(ui.painter(), chev_box, seta, chev_fg);

        // Coluna: Ferramenta
        let tool_rect = cell_rect(row_rect, x_tool, col_tool);
        ui.painter().text(
          pos2(tool_rect.left(), tool_rect.center().y),
          Align2::LEFT_CENTER,
          snap.dep.rotulo(),
          FontId::new(13.0, fam_semibold()),
          t.ink_strong,
        );

        // Coluna: Status
        let status_rect = cell_rect(row_rect, x_status, col_status);
        ui.scope_builder(
          egui::UiBuilder::new()
            .max_rect(status_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
          |ui| {
            ui.set_clip_rect(status_rect);
            if app.verificando_deps {
              widgets::status_pill(ui, t, "CHECANDO", Tone::Neutral);
            } else if encontrada {
              widgets::status_pill(ui, t, "OK", Tone::Good);
            } else {
              widgets::status_pill(ui, t, "FALTA", Tone::Bad);
            }
          },
        );

        // Coluna: Versão (truncada com retângulo fixo)
        let ver_rect = cell_rect(row_rect, x_version, col_version);
        let ver = snap.versao.as_deref().unwrap_or("—");
        let curto = ver.lines().next().unwrap_or(ver);
        let ver_font = FontId::new(11.5, FontFamily::Monospace);
        let ver_color = if encontrada { t.muted } else { t.faint };
        let ver_full_w = ui
          .painter()
          .layout_no_wrap(curto.to_string(), ver_font.clone(), ver_color)
          .size()
          .x;
        let ver_truncated = ver_full_w > ver_rect.width() || ver.contains('\n');
        ui.scope_builder(
          egui::UiBuilder::new()
            .max_rect(ver_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
          |ui| {
            ui.set_clip_rect(ver_rect);
            ui.add(
              egui::Label::new(
                egui::RichText::new(curto).font(ver_font).color(ver_color),
              )
              .truncate()
              .selectable(false),
            );
          },
        );

        // Coluna: Caminho (truncado com retângulo fixo)
        let path_rect = cell_rect(row_rect, x_path, col_path);
        let path_str = snap
          .caminho
          .as_ref()
          .map(|p| p.display().to_string())
          .unwrap_or_else(|| "Não localizado no PATH ou [dependencies]".into());
        let path_font = FontId::new(11.5, FontFamily::Monospace);
        let path_color = if encontrada { t.muted } else { t.faint };
        let path_full_w = ui
          .painter()
          .layout_no_wrap(path_str.clone(), path_font.clone(), path_color)
          .size()
          .x;
        let path_truncated = path_full_w > path_rect.width();
        ui.scope_builder(
          egui::UiBuilder::new()
            .max_rect(path_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
          |ui| {
            ui.set_clip_rect(path_rect);
            ui.add(
              egui::Label::new(
                egui::RichText::new(&path_str)
                  .font(path_font)
                  .color(path_color),
              )
              .truncate()
              .selectable(false),
            );
          },
        );

        // Tooltip contextual para células truncadas sem bloquear clique na linha
        if row_hovered {
          let tip = if let Some(pos) = ui.ctx().pointer_hover_pos() {
            if ver_rect.contains(pos) && ver_truncated {
              Some(ver.to_string())
            } else if path_rect.contains(pos) && path_truncated {
              Some(path_str.clone())
            } else {
              Some(if expandido {
                "Clique para recolher detalhes".to_string()
              } else {
                "Clique para expandir detalhes".to_string()
              })
            }
          } else {
            None
          };
          if let Some(texto_tip) = tip {
            row_resp.clone().on_hover_text(texto_tip);
          }
        }

        if row_resp.clicked() {
          app.deps_detalhes[idx] = !app.deps_detalhes[idx];
        }

        let tem_borda_inferior = expandido || i + 1 < total_deps;
        if tem_borda_inferior {
          ui.painter().line_segment(
            [
              pos2(row_rect.left(), row_rect.bottom() - 0.5),
              pos2(row_rect.right(), row_rect.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, t.table_divider),
          );
        }

        if app.deps_detalhes[idx] {
          let accent_bar_color = if app.verificando_deps {
            t.line_strong
          } else if encontrada {
            t.good
          } else {
            t.bad
          };

          let detail_resp = egui::Frame::new()
            .fill(t.sunken)
            .inner_margin(egui::Margin {
              left: x_tool as i8,
              right: row_pad_x as i8,
              top: 4,
              bottom: 6,
            })
            .show(ui, |ui| {
              let avail_w = ui.available_width().max(240.0);
              ui.set_width(avail_w);
              ui.spacing_mut().item_spacing.y = 0.0;

              let label_w = (avail_w * 0.22).clamp(158.0, 210.0);
              let gap_x = 20.0_f32;
              let copy_col_w = 24.0_f32;
              let copy_gap = 8.0_f32;

              let caminho = snap
                .caminho
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Não localizado".into());
              let versao = snap
                .versao
                .as_deref()
                .unwrap_or("Não disponível")
                .to_string();
              let nomes = snap.dep.nomes().join(", ");

              let mut linhas: Vec<(&str, String, bool, Option<Color32>, bool)> = vec![
                ("Função", snap.dep.uso().to_string(), false, None, false),
                (
                  "Caminho completo",
                  caminho,
                  true,
                  if !encontrada { Some(t.warn) } else { None },
                  encontrada,
                ),
                ("Versão detectada", versao, true, None, encontrada),
                (
                  "Comando de versão",
                  snap.dep.argumento_versao().to_string(),
                  true,
                  None,
                  false,
                ),
                ("Nomes procurados", nomes, true, None, false),
                (
                  "Chave em [dependencies]",
                  snap.dep.chave().to_string(),
                  true,
                  None,
                  false,
                ),
              ];
              if !encontrada && !app.verificando_deps {
                linhas.push((
                  "Como resolver",
                  snap.dep.dica().to_string(),
                  false,
                  Some(t.warn),
                  false,
                ));
              }

              let total_linhas = linhas.len();
              for (li, (nome, valor, mono, destaque, copiavel)) in linhas.into_iter().enumerate() {
                let value_w = if copiavel {
                  (avail_w - label_w - gap_x - copy_col_w - copy_gap).max(120.0)
                } else {
                  (avail_w - label_w - gap_x).max(120.0)
                };
                let cor_val = destaque.unwrap_or(t.ink);
                let val_font = FontId::new(
                  12.0,
                  if mono {
                    FontFamily::Monospace
                  } else {
                    FontFamily::Proportional
                  },
                );

                let row_inner = ui
                  .horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    // Padding vertical uniforme via container
                    ui.vertical(|ui| {
                      ui.add_space(7.0);
                      let (lbl_rect, _) =
                        ui.allocate_exact_size(vec2(label_w, 18.0), Sense::hover());
                      ui.painter().text(
                        pos2(lbl_rect.left(), lbl_rect.top()),
                        Align2::LEFT_TOP,
                        nome,
                        FontId::new(12.0, fam_medium()),
                        t.muted,
                      );
                      ui.add_space(7.0);
                    });
                    ui.add_space(gap_x);
                    ui.vertical(|ui| {
                      ui.set_width(value_w);
                      ui.add_space(7.0);
                      ui.add(
                        egui::Label::new(
                          egui::RichText::new(&valor).font(val_font).color(cor_val),
                        )
                        .wrap(),
                      );
                      ui.add_space(7.0);
                    });
                    if copiavel {
                      ui.add_space(copy_gap);
                      ui.vertical(|ui| {
                        ui.add_space(4.0);
                        let tip = format!("Copiar {nome}");
                        if widgets::icon_button(ui, t, Icon::Copy, false, 22.0, &tip).clicked() {
                          ui.ctx().copy_text(valor.clone());
                        }
                        ui.add_space(4.0);
                      });
                    }
                  })
                  .response;

                if li + 1 < total_linhas {
                  ui.painter().line_segment(
                    [
                      pos2(row_inner.rect.left(), row_inner.rect.bottom()),
                      pos2(row_inner.rect.left() + avail_w, row_inner.rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, t.table_divider),
                  );
                }
              }
            })
            .response;

          // Barra lateral vertical de status no painel expandido (2px internos à borda de 1px)
          let bar = Rect::from_min_max(
            pos2(detail_resp.rect.left() + 1.0, detail_resp.rect.top()),
            pos2(detail_resp.rect.left() + 3.0, detail_resp.rect.bottom()),
          );
          ui.painter()
            .rect_filled(bar, CornerRadius::ZERO, accent_bar_color);

          if i + 1 < total_deps {
            ui.painter().line_segment(
              [
                pos2(detail_resp.rect.left(), detail_resp.rect.bottom() - 0.5),
                pos2(detail_resp.rect.right(), detail_resp.rect.bottom() - 0.5),
              ],
              Stroke::new(1.0_f32, t.line),
            );
          }
        }
      }
    });

  // Borda externa nítida desenhada por cima dos fundos do cabeçalho e das linhas
  ui.painter().rect_stroke(
    outer.response.rect,
    CornerRadius::ZERO,
    t.hairline(),
    StrokeKind::Inside,
  );
}


