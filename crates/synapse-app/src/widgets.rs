use eframe::egui::{
  self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui,
  Vec2, pos2, vec2,
};

use crate::theme::{self, Tokens, fam_bold, fam_medium, fam_semibold};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
  Sun,
  Moon,
  Settings,
  Terminal,
  Refresh,
  Folder,
  Copy,
  Trash,
  Edit,
  ChevronDown,
  ChevronUp,
  Close,
  Grid,
  List,
  Image,
  Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
  Primary,
  Secondary,
  AccentOutline,
  Danger,
  Subtle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
  Neutral,
  Accent,
  Good,
  Warn,
  Bad,
}

impl Tone {
  pub fn color(self, t: &Tokens) -> Color32 {
    match self {
      Self::Neutral => t.muted,
      Self::Accent => t.accent_ink,
      Self::Good => t.good,
      Self::Warn => t.warn,
      Self::Bad => t.bad,
    }
  }
}

/// Desenha um ícone vetorial minimalista e nítido (1px–1.5px stroke) no centro de `rect`.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
  let c = rect.center();
  let s = rect.width().min(rect.height()) * 0.42;
  let st = Stroke::new(1.4_f32, color);

  match icon {
    Icon::Edit => {
      // Lápis: corpo inclinado, ponta e base.
      let ponta = pos2(c.x - s * 0.8, c.y + s * 0.8);
      let a = pos2(c.x - s * 0.7, c.y + s * 0.3);
      let b = pos2(c.x - s * 0.3, c.y + s * 0.7);
      let topo_a = pos2(c.x + s * 0.45, c.y - s * 0.85);
      let topo_b = pos2(c.x + s * 0.85, c.y - s * 0.45);
      for linha in [
        [ponta, a],
        [a, topo_a],
        [topo_a, topo_b],
        [topo_b, b],
        [b, ponta],
      ] {
        painter.line_segment(linha, st);
      }
    }
    Icon::ChevronDown | Icon::ChevronUp => {
      let d = if icon == Icon::ChevronDown {
        s * 0.35
      } else {
        -s * 0.35
      };
      painter.line_segment([pos2(c.x - s * 0.7, c.y - d), pos2(c.x, c.y + d)], st);
      painter.line_segment([pos2(c.x, c.y + d), pos2(c.x + s * 0.7, c.y - d)], st);
    }
    Icon::Sun => {
      painter.circle_stroke(c, s * 0.46, st);
      for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        let d = vec2(a.cos(), a.sin());
        painter.line_segment([c + d * (s * 0.72), c + d * (s * 1.0)], st);
      }
    }
    Icon::Moon => {
      // Lua crescente nítida desenhada por dois arcos unidos
      let steps = 16;
      let start = -0.35_f32;
      let end = std::f32::consts::PI + 1.05;
      let r_out = s * 0.82;
      let mut pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
          let a = start + (end - start) * (i as f32 / steps as f32);
          c + vec2(a.cos(), a.sin()) * r_out
        })
        .collect();
      let p_end = *pts.last().unwrap_or(&c);
      let p_start = *pts.first().unwrap_or(&c);
      let ctrl = c + vec2(-s * 0.05, s * 0.05);
      for i in 1..steps {
        let t = i as f32 / steps as f32;
        let inv = 1.0 - t;
        pts.push(pos2(
          inv * inv * p_end.x + 2.0 * inv * t * ctrl.x + t * t * p_start.x,
          inv * inv * p_end.y + 2.0 * inv * t * ctrl.y + t * t * p_start.y,
        ));
      }
      pts.push(p_start);
      painter.add(egui::Shape::line(pts, st));
    }
    Icon::Settings => {
      painter.circle_stroke(c, s * 0.35, st);
      painter.circle_stroke(c, s * 0.70, st);
      for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        let d = vec2(a.cos(), a.sin());
        painter.line_segment(
          [c + d * (s * 0.70), c + d * (s * 0.98)],
          Stroke::new(1.8_f32, color),
        );
      }
    }
    Icon::Terminal => {
      let r = Rect::from_center_size(c, vec2(s * 1.9, s * 1.55));
      painter.rect_stroke(r, CornerRadius::ZERO, st, StrokeKind::Inside);
      painter.line_segment(
        [
          pos2(r.left() + s * 0.38, c.y - s * 0.28),
          pos2(r.left() + s * 0.74, c.y),
        ],
        st,
      );
      painter.line_segment(
        [
          pos2(r.left() + s * 0.74, c.y),
          pos2(r.left() + s * 0.38, c.y + s * 0.28),
        ],
        st,
      );
      painter.line_segment(
        [
          pos2(r.left() + s * 0.98, c.y + s * 0.28),
          pos2(r.left() + s * 1.46, c.y + s * 0.28),
        ],
        st,
      );
    }
    Icon::Refresh => {
      let steps = 18;
      let start = -0.35_f32;
      let end = std::f32::consts::TAU - 1.05;
      let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
          let a = start + (end - start) * (i as f32 / steps as f32);
          c + vec2(a.cos(), a.sin()) * (s * 0.78)
        })
        .collect();
      painter.add(egui::Shape::line(pts, st));
      let tip = c + vec2(start.cos(), start.sin()) * (s * 0.78);
      painter.line_segment([tip, tip + vec2(-s * 0.42, -s * 0.05)], st);
      painter.line_segment([tip, tip + vec2(s * 0.02, -s * 0.44)], st);
    }
    Icon::Folder => {
      let w = s * 1.9;
      let h = s * 1.45;
      let x0 = c.x - w * 0.5;
      let y0 = c.y - h * 0.42;
      let pts = vec![
        pos2(x0, y0 + h),
        pos2(x0, y0),
        pos2(x0 + w * 0.40, y0),
        pos2(x0 + w * 0.52, y0 + h * 0.20),
        pos2(x0 + w, y0 + h * 0.20),
        pos2(x0 + w, y0 + h),
        pos2(x0, y0 + h),
      ];
      painter.add(egui::Shape::line(pts, st));
    }
    Icon::Copy => {
      let back = Rect::from_center_size(c + vec2(-s * 0.22, -s * 0.22), vec2(s * 1.1, s * 1.2));
      let front = Rect::from_center_size(c + vec2(s * 0.22, s * 0.22), vec2(s * 1.1, s * 1.2));
      painter.line_segment([back.left_bottom(), back.left_top()], st);
      painter.line_segment([back.left_top(), back.right_top()], st);
      painter.rect_stroke(front, CornerRadius::ZERO, st, StrokeKind::Inside);
    }
    Icon::Trash => {
      let w = s * 1.3;
      let top_y = c.y - s * 0.52;
      painter.line_segment(
        [pos2(c.x - w * 0.65, top_y), pos2(c.x + w * 0.65, top_y)],
        st,
      );
      painter.line_segment(
        [
          pos2(c.x - w * 0.25, top_y - s * 0.22),
          pos2(c.x + w * 0.25, top_y - s * 0.22),
        ],
        st,
      );
      let body = Rect::from_min_max(
        pos2(c.x - w * 0.5, top_y + s * 0.10),
        pos2(c.x + w * 0.5, c.y + s * 0.78),
      );
      painter.rect_stroke(body, CornerRadius::ZERO, st, StrokeKind::Inside);
      painter.line_segment(
        [
          pos2(c.x - w * 0.18, body.top() + s * 0.25),
          pos2(c.x - w * 0.18, body.bottom() - s * 0.22),
        ],
        st,
      );
      painter.line_segment(
        [
          pos2(c.x + w * 0.18, body.top() + s * 0.25),
          pos2(c.x + w * 0.18, body.bottom() - s * 0.22),
        ],
        st,
      );
    }
    Icon::Close => {
      let d = s * 0.68;
      painter.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], st);
      painter.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], st);
    }
    Icon::Grid => {
      let cell = s * 0.68;
      let gap = s * 0.26;
      for dx in [-1.0_f32, 1.0] {
        for dy in [-1.0_f32, 1.0] {
          let r = Rect::from_center_size(
            c + vec2(dx * (cell * 0.5 + gap * 0.5), dy * (cell * 0.5 + gap * 0.5)),
            vec2(cell, cell),
          );
          painter.rect_stroke(r, CornerRadius::ZERO, st, StrokeKind::Inside);
        }
      }
    }
    Icon::List => {
      for dy in [-s * 0.58, 0.0, s * 0.58] {
        painter.line_segment(
          [
            pos2(c.x - s * 0.88, c.y + dy),
            pos2(c.x - s * 0.58, c.y + dy),
          ],
          st,
        );
        painter.line_segment(
          [
            pos2(c.x - s * 0.30, c.y + dy),
            pos2(c.x + s * 0.88, c.y + dy),
          ],
          st,
        );
      }
    }
    Icon::Image => {
      let r = Rect::from_center_size(c, vec2(s * 1.85, s * 1.5));
      painter.rect_stroke(r, CornerRadius::ZERO, st, StrokeKind::Inside);
      painter.circle_stroke(pos2(r.left() + s * 0.52, r.top() + s * 0.46), s * 0.16, st);
      let pts = vec![
        pos2(r.left() + s * 0.18, r.bottom() - s * 0.22),
        pos2(r.left() + s * 0.72, r.bottom() - s * 0.74),
        pos2(r.left() + s * 1.12, r.bottom() - s * 0.38),
        pos2(r.left() + s * 1.42, r.bottom() - s * 0.62),
        pos2(r.right() - s * 0.16, r.bottom() - s * 0.22),
      ];
      painter.add(egui::Shape::line(pts, st));
    }
    Icon::Video => {
      let r = Rect::from_center_size(c, vec2(s * 1.9, s * 1.48));
      painter.rect_stroke(r, CornerRadius::ZERO, st, StrokeKind::Inside);
      let tri = vec![
        pos2(c.x - s * 0.24, c.y - s * 0.38),
        pos2(c.x + s * 0.42, c.y),
        pos2(c.x - s * 0.24, c.y + s * 0.38),
      ];
      painter.add(egui::Shape::closed_line(tri, st));
    }
  }
}

/// Barra inferior de 2px característica do ArtCraft Launcher na aba/segmento ativo.
pub fn paint_underline(painter: &egui::Painter, rect: Rect, color: Color32) {
  let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.right_bottom());
  painter.rect_filled(bar, CornerRadius::ZERO, color);
}

/// Grupo de abas unidas (segmented strip) com borda externa de 1px e divisórias verticais.
pub fn segmented_tabs<T: Copy + PartialEq>(
  ui: &mut Ui,
  t: &Tokens,
  height: f32,
  current: &mut T,
  items: &[(T, &str, Option<Color32>)],
) {
  let font = FontId::new(13.0, fam_semibold());
  let pad_x = 16.0;
  let widths: Vec<f32> = items
    .iter()
    .map(|(_, label, dot)| {
      let galley = ui
        .painter()
        .layout_no_wrap((*label).to_string(), font.clone(), t.ink);
      galley.size().x + pad_x * 2.0 + if dot.is_some() { 11.0 } else { 0.0 }
    })
    .collect();
  let total_w: f32 = widths.iter().sum();
  let (group_rect, _) = ui.allocate_exact_size(vec2(total_w, height), Sense::hover());

  let mut x = group_rect.left();
  for (idx, (val, label, dot)) in items.iter().enumerate() {
    let w = widths[idx];
    let cell = Rect::from_min_size(pos2(x, group_rect.top()), vec2(w, height));
    let id = ui.id().with(("seg_tab", idx, *label));
    let resp = ui.interact(cell, id, Sense::click());
    if resp.clicked() {
      *current = *val;
    }
    let active = *current == *val;
    let fill = if active {
      t.segment_selected
    } else if resp.hovered() {
      t.hover
    } else {
      t.surface
    };
    ui.painter().rect_filled(cell, CornerRadius::ZERO, fill);
    if active {
      paint_underline(ui.painter(), cell, t.accent);
    }
    if idx > 0 {
      ui.painter().line_segment(
        [
          pos2(cell.left(), cell.top()),
          pos2(cell.left(), cell.bottom()),
        ],
        Stroke::new(1.0_f32, t.border_nav),
      );
    }
    let fg = if active {
      t.ink_strong
    } else if resp.hovered() {
      t.ink
    } else {
      t.muted
    };
    let text_x = if dot.is_some() {
      cell.center().x - 5.0
    } else {
      cell.center().x
    };
    let galley = ui
      .painter()
      .layout_no_wrap((*label).to_string(), font.clone(), fg);
    let tx = text_x - galley.size().x * 0.5;
    let ty = cell.center().y - galley.size().y * 0.5;
    ui.painter().galley(pos2(tx, ty), galley.clone(), fg);
    if let Some(dot_color) = dot {
      ui.painter().circle_filled(
        pos2(tx + galley.size().x + 8.0, cell.center().y),
        3.0,
        *dot_color,
      );
    }
    if resp.hovered() {
      ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    x += w;
  }
  ui.painter().rect_stroke(
    group_rect,
    CornerRadius::ZERO,
    Stroke::new(1.0_f32, t.border_nav),
    StrokeKind::Outside,
  );
}

/// Controle segmentado compacto com largura igual para escolhas binárias/ternárias.
pub fn segmented_choice<T: Copy + PartialEq>(
  ui: &mut Ui,
  t: &Tokens,
  id_salt: &str,
  current: &mut T,
  items: &[(T, &str)],
) {
  let height = 32.0;
  let avail = ui.available_width().max(120.0);
  let cell_w = (avail / items.len() as f32).floor();
  let (group_rect, _) =
    ui.allocate_exact_size(vec2(cell_w * items.len() as f32, height), Sense::hover());

  for (idx, (val, label)) in items.iter().enumerate() {
    let cell = Rect::from_min_size(
      pos2(group_rect.left() + cell_w * idx as f32, group_rect.top()),
      vec2(cell_w, height),
    );
    let id = ui.id().with((id_salt, idx));
    let resp = ui.interact(cell, id, Sense::click());
    if resp.clicked() {
      *current = *val;
    }
    let active = *current == *val;
    let fill = if active {
      t.segment_selected
    } else if resp.hovered() {
      t.hover
    } else {
      t.control
    };
    ui.painter().rect_filled(cell, CornerRadius::ZERO, fill);
    if active {
      paint_underline(ui.painter(), cell, t.accent);
    }
    if idx > 0 {
      ui.painter().line_segment(
        [
          pos2(cell.left(), cell.top()),
          pos2(cell.left(), cell.bottom()),
        ],
        Stroke::new(1.0_f32, t.line),
      );
    }
    let fg = if active { t.ink_strong } else { t.muted };
    ui.painter().text(
      cell.center(),
      Align2::CENTER_CENTER,
      *label,
      FontId::new(12.5, if active { fam_semibold() } else { fam_medium() }),
      fg,
    );
    if resp.hovered() {
      ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
  }
  ui.painter().rect_stroke(
    group_rect,
    CornerRadius::ZERO,
    Stroke::new(1.0_f32, t.line_strong),
    StrokeKind::Outside,
  );
}

/// Botão retangular nítido estilo ArtCraft (`Open`, `Update`, `Install`).
pub fn action_button(
  ui: &mut Ui,
  t: &Tokens,
  label: &str,
  style: ButtonStyle,
  min_width: f32,
  height: f32,
) -> Response {
  let font = FontId::new(13.0, fam_semibold());
  let text_w = ui
    .painter()
    .layout_no_wrap(label.to_string(), font.clone(), t.ink)
    .size()
    .x;
  let w = (text_w + 26.0).max(min_width);
  let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::click());
  let enabled = ui.is_enabled();
  let hovered = enabled && resp.hovered();
  let pressed = enabled && resp.is_pointer_button_down_on();

  let (fill, border, fg) = match style {
    ButtonStyle::Primary => {
      if !enabled {
        (t.control, t.line, t.faint)
      } else if pressed {
        (theme::tint(t.accent, 0.85), t.accent, t.accent_fg)
      } else if hovered {
        (
          t.accent_ink.lerp_to_gamma(t.accent, 0.55),
          t.accent,
          t.accent_fg,
        )
      } else {
        (t.accent, t.accent, t.accent_fg)
      }
    }
    ButtonStyle::Secondary => {
      if !enabled {
        (t.sunken, t.line, t.faint)
      } else if pressed {
        (t.pressed, t.accent, t.ink_strong)
      } else if hovered {
        (t.hover, t.hover_border, t.ink_strong)
      } else {
        (t.control, t.line_strong, t.ink)
      }
    }
    ButtonStyle::AccentOutline => {
      if !enabled {
        (t.sunken, t.line, t.faint)
      } else if pressed {
        (theme::tint(t.accent, 0.24), t.accent, t.accent_ink)
      } else if hovered {
        (theme::tint(t.accent, 0.18), t.accent, t.ink_strong)
      } else {
        (t.accent_soft, theme::tint(t.accent, 0.55), t.accent_ink)
      }
    }
    ButtonStyle::Danger => {
      if !enabled {
        (t.sunken, t.line, t.faint)
      } else if hovered || pressed {
        (t.danger_hover, t.bad, t.bad)
      } else {
        (t.control, t.danger_border, t.bad)
      }
    }
    ButtonStyle::Subtle => {
      if !enabled {
        (Color32::TRANSPARENT, Color32::TRANSPARENT, t.faint)
      } else if hovered {
        (t.hover, t.line, t.ink_strong)
      } else {
        (Color32::TRANSPARENT, Color32::TRANSPARENT, t.muted)
      }
    }
  };

  ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
  if border != Color32::TRANSPARENT {
    ui.painter().rect_stroke(
      rect,
      CornerRadius::ZERO,
      Stroke::new(1.0_f32, border),
      StrokeKind::Inside,
    );
  }
  ui.painter()
    .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
  if hovered {
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
  }
  resp
}

/// Botão quadrado com ícone vetorial e borda de 1px (estilo header do ArtCraft Launcher).
pub fn icon_button(
  ui: &mut Ui,
  t: &Tokens,
  icon: Icon,
  active: bool,
  size: f32,
  tooltip: &str,
) -> Response {
  let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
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
    paint_underline(ui.painter(), rect, t.accent);
  }
  paint_icon(ui.painter(), rect, icon, fg);
  if hovered {
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
  }
  resp.on_hover_text(tooltip)
}

/// Botão retangular largo ocupando toda a largura disponível (para CTAs principais).
pub fn full_button(
  ui: &mut Ui,
  t: &Tokens,
  label: &str,
  style: ButtonStyle,
  height: f32,
) -> Response {
  let w = ui.available_width().max(120.0);
  action_button(ui, t, label, style, w, height)
}

/// Card retangular estilo ArtCraft com superfície elevada e borda de 1px.
pub fn card<R>(ui: &mut Ui, t: &Tokens, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
  egui::Frame::new()
    .fill(t.surface)
    .stroke(t.hairline())
    .corner_radius(CornerRadius::ZERO)
    .inner_margin(egui::Margin::same(16))
    .show(ui, |ui| {
      ui.set_width(ui.available_width());
      add_contents(ui)
    })
    .inner
}

/// Card compacto com padding menor.
pub fn card_compact<R>(
  ui: &mut Ui,
  t: &Tokens,
  fill: Color32,
  add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
  egui::Frame::new()
    .fill(fill)
    .stroke(t.hairline())
    .corner_radius(CornerRadius::ZERO)
    .inner_margin(egui::Margin::symmetric(12, 10))
    .show(ui, |ui| {
      ui.set_width(ui.available_width());
      add_contents(ui)
    })
    .inner
}

/// Rótulo micro uppercase estilo ArtCraft (`APP`, `DESCRIPTION`, `EDITOR`, `FORMAT`).
pub fn hud_label(ui: &mut Ui, t: &Tokens, text: &str) {
  let spaced = text.to_uppercase();
  ui.label(
    egui::RichText::new(spaced)
      .font(FontId::new(10.5, fam_semibold()))
      .color(t.faint),
  );
}

/// Título de seção dentro de um card.
pub fn card_title(ui: &mut Ui, t: &Tokens, title: &str, subtitle: Option<&str>) {
  ui.label(
    egui::RichText::new(title)
      .font(FontId::new(14.5, fam_bold()))
      .color(t.ink_strong),
  );
  if let Some(sub) = subtitle {
    ui.add_space(1.0);
    ui.label(
      egui::RichText::new(sub)
        .font(FontId::new(12.0, egui::FontFamily::Proportional))
        .color(t.muted),
    );
  }
}

/// Badge/pill retangular flat de status.
pub fn status_pill(ui: &mut Ui, t: &Tokens, text: &str, tone: Tone) {
  let color = tone.color(t);
  let fill = theme::tint(color, if t.dark { 0.14 } else { 0.10 });
  let stroke = Stroke::new(
    1.0_f32,
    theme::tint(color, if t.dark { 0.42 } else { 0.35 }),
  );
  egui::Frame::new()
    .fill(fill)
    .stroke(stroke)
    .corner_radius(CornerRadius::ZERO)
    .inner_margin(egui::Margin::symmetric(7, 2))
    .show(ui, |ui| {
      ui.label(
        egui::RichText::new(text)
          .font(FontId::new(10.5, fam_semibold()))
          .color(color),
      );
    });
}

/// Banner informativo/erro/aviso flat com barra lateral de destaque.
pub fn banner(ui: &mut Ui, t: &Tokens, text: &str, tone: Tone) {
  let color = tone.color(t);
  let fill = theme::tint(color, if t.dark { 0.10 } else { 0.08 });
  let resp = egui::Frame::new()
    .fill(fill)
    .stroke(Stroke::new(1.0_f32, theme::tint(color, 0.38)))
    .corner_radius(CornerRadius::ZERO)
    .inner_margin(egui::Margin::symmetric(12, 8))
    .show(ui, |ui| {
      ui.set_width(ui.available_width());
      ui.label(
        egui::RichText::new(text)
          .font(FontId::new(12.5, fam_medium()))
          .color(if tone == Tone::Neutral { t.ink } else { color }),
      );
    })
    .response;
  let bar = Rect::from_min_max(
    resp.rect.left_top(),
    pos2(resp.rect.left() + 3.0, resp.rect.bottom()),
  );
  ui.painter().rect_filled(bar, CornerRadius::ZERO, color);
}

/// Switch flat quadrado (sem bolha redonda, estilo ArtCraft).
pub fn toggle_switch(ui: &mut Ui, t: &Tokens, value: &mut bool, label: &str) -> Response {
  let mut changed = false;
  let resp = ui.horizontal(|ui| {
    let track_size = vec2(32.0, 18.0);
    let (rect, switch_resp) = ui.allocate_exact_size(track_size, Sense::click());
    if switch_resp.clicked() {
      *value = !*value;
      changed = true;
    }
    let track_fill = if *value { t.accent } else { t.toggle_off };
    ui.painter()
      .rect_filled(rect, CornerRadius::ZERO, track_fill);
    if !*value {
      ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, t.line_strong),
        StrokeKind::Inside,
      );
    }
    let knob_size = 12.0;
    let kx = if *value {
      rect.right() - knob_size - 3.0
    } else {
      rect.left() + 3.0
    };
    let knob = Rect::from_min_size(
      pos2(kx, rect.center().y - knob_size * 0.5),
      Vec2::splat(knob_size),
    );
    ui.painter()
      .rect_filled(knob, CornerRadius::ZERO, t.toggle_knob);
    if switch_resp.hovered() {
      ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.add_space(4.0);
    let lbl_resp = ui.add(
      egui::Label::new(
        egui::RichText::new(label)
          .font(FontId::new(13.0, egui::FontFamily::Proportional))
          .color(if *value { t.ink_strong } else { t.ink }),
      )
      .sense(Sense::click()),
    );
    if lbl_resp.clicked() {
      *value = !*value;
      changed = true;
    }
    switch_resp.union(lbl_resp)
  });
  let mut r = resp.inner;
  if changed {
    r.mark_changed();
  }
  r
}

/// Linha chave/valor limpa para painéis de resumo.
pub fn kv_row(ui: &mut Ui, t: &Tokens, key: &str, value: &str, accent: bool) {
  ui.horizontal(|ui| {
    ui.label(
      egui::RichText::new(key)
        .font(FontId::new(12.0, egui::FontFamily::Proportional))
        .color(t.muted),
    );
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
      ui.label(
        egui::RichText::new(value)
          .font(FontId::new(12.0, fam_semibold()))
          .color(if accent { t.accent_ink } else { t.ink }),
      );
    });
  });
  let y = ui.cursor().top();
  let left = ui.min_rect().left();
  let right = ui.max_rect().right();
  ui.painter().line_segment(
    [pos2(left, y - 3.0), pos2(right, y - 3.0)],
    Stroke::new(1.0_f32, t.table_divider),
  );
}

/// Combo box alinhado com largura flexível e rótulo acima.
pub fn combo_field<T: Clone + PartialEq + 'static>(
  ui: &mut Ui,
  t: &Tokens,
  id_salt: &str,
  label: &str,
  atual: &mut T,
  itens: &[(T, String)],
) {
  ui.vertical(|ui| {
    ui.spacing_mut().item_spacing.y = 4.0;
    hud_label(ui, t, label);
    let selecionado = itens
      .iter()
      .find(|(v, _)| v == atual)
      .map(|(_, s)| s.as_str())
      .unwrap_or("—");
    let width = ui.available_width().max(120.0);
    egui::ComboBox::from_id_salt(id_salt)
      .width(width)
      .height(360.0)
      .selected_text(selecionado)
      .show_ui(ui, |ui| {
        for (valor, texto) in itens {
          ui.selectable_value(atual, valor.clone(), texto);
        }
      });
  });
}

/// Monograma colorido em quadrado (estilo ícones da suíte Craft) para cada editor de vídeo.
pub fn editor_monogram(ui: &mut Ui, t: &Tokens, nome: &str, idx: usize, size: f32) {
  let palette = [
    Color32::from_rgb(0x0F, 0xB5, 0x67), // Emerald
    Color32::from_rgb(0x54, 0x68, 0xFF), // Craft Blue
    Color32::from_rgb(0x9A, 0x5B, 0xFF), // Purple
    Color32::from_rgb(0xE8, 0x6B, 0x2C), // Orange
    Color32::from_rgb(0x1E, 0x9E, 0xC4), // Cyan
    Color32::from_rgb(0xD9, 0x46, 0x8F), // Magenta
    Color32::from_rgb(0xC9, 0x92, 0x16), // Gold
    Color32::from_rgb(0x2B, 0xA8, 0x8C), // Teal
  ];
  let color = palette[idx % palette.len()];
  let initials: String = nome
    .split_whitespace()
    .filter_map(|w| w.chars().next())
    .take(2)
    .collect::<String>()
    .to_uppercase();
  let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
  ui.painter().rect_filled(
    rect,
    CornerRadius::ZERO,
    theme::tint(color, if t.dark { 0.22 } else { 0.14 }),
  );
  ui.painter().rect_stroke(
    rect,
    CornerRadius::ZERO,
    Stroke::new(
      1.0_f32,
      theme::tint(color, if t.dark { 0.55 } else { 0.40 }),
    ),
    StrokeKind::Inside,
  );
  ui.painter().text(
    rect.center(),
    Align2::CENTER_CENTER,
    initials,
    FontId::new(size * 0.36, fam_bold()),
    if t.dark {
      color.lerp_to_gamma(Color32::WHITE, 0.35)
    } else {
      color.lerp_to_gamma(Color32::BLACK, 0.25)
    },
  );
}

/// Barra de progresso flat (sem cantos arredondados).
pub fn progress_bar(ui: &mut Ui, t: &Tokens, value: f32, height: f32) {
  let w = ui.available_width().max(40.0);
  let (rect, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
  ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
  ui.painter()
    .rect_stroke(rect, CornerRadius::ZERO, t.hairline(), StrokeKind::Inside);
  let frac = value.clamp(0.0, 1.0);
  if frac > 0.0 {
    let fill_rect = Rect::from_min_size(rect.min, vec2(rect.width() * frac, rect.height()));
    ui.painter()
      .rect_filled(fill_rect, CornerRadius::ZERO, t.good);
  }
}

/// Barra fina de separação horizontal com cor de token.
pub fn divider(ui: &mut Ui, t: &Tokens) {
  let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(1.0), 1.0), Sense::hover());
  ui.painter().rect_filled(rect, CornerRadius::ZERO, t.line);
}
