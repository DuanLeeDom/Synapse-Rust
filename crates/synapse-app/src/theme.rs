use std::sync::Arc;

use eframe::egui::{
  self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
  Visuals,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModoTema {
  #[default]
  Escuro,
  Claro,
}

impl ModoTema {
  pub fn chave(self) -> &'static str {
    match self {
      Self::Escuro => "escuro",
      Self::Claro => "claro",
    }
  }

  pub fn from_chave(s: &str) -> Self {
    match s.trim().to_ascii_lowercase().as_str() {
      "claro" | "light" => Self::Claro,
      _ => Self::Escuro,
    }
  }

  pub fn escuro(self) -> bool {
    matches!(self, Self::Escuro)
  }

  pub fn alternar(self) -> Self {
    match self {
      Self::Escuro => Self::Claro,
      Self::Claro => Self::Escuro,
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Acento {
  #[default]
  Esmeralda,
  AzulCraft,
  Ambar,
  Ardosia,
}

impl Acento {
  pub const TODOS: [Self; 4] = [Self::Esmeralda, Self::AzulCraft, Self::Ambar, Self::Ardosia];

  pub fn chave(self) -> &'static str {
    match self {
      Self::Esmeralda => "esmeralda",
      Self::AzulCraft => "azul_craft",
      Self::Ambar => "ambar",
      Self::Ardosia => "ardosia",
    }
  }

  pub fn from_chave(s: &str) -> Self {
    match s.trim().to_ascii_lowercase().as_str() {
      "azul_craft" | "craft" | "blue" => Self::AzulCraft,
      "ambar" | "amber" => Self::Ambar,
      "ardosia" | "slate" => Self::Ardosia,
      _ => Self::Esmeralda,
    }
  }

  pub fn rotulo(self) -> &'static str {
    match self {
      Self::Esmeralda => "Esmeralda",
      Self::AzulCraft => "Azul Craft",
      Self::Ambar => "Âmbar",
      Self::Ardosia => "Ardósia",
    }
  }

  pub fn descricao(self) -> &'static str {
    match self {
      Self::Esmeralda => "Verde oficial do Synapse",
      Self::AzulCraft => "Azul assinatura ArtCraft",
      Self::Ambar => "Estúdio quente e contrastado",
      Self::Ardosia => "Neutro minimalista",
    }
  }

  /// (fill, ink) para o modo escuro ou claro.
  pub fn cores(self, escuro: bool) -> (Color32, Color32) {
    match (self, escuro) {
      // Synapse Emerald — harmoniza com o ícone oficial do louva-a-deus
      (Self::Esmeralda, true) => (hex(0x0FB567), hex(0x3FD698)),
      (Self::Esmeralda, false) => (hex(0x059652), hex(0x047840)),
      // ArtCraft Launcher Blue — exatos tokens de storytold/craft-launcher
      (Self::AzulCraft, true) => (hex(0x5468FF), hex(0x8EA2FF)),
      (Self::AzulCraft, false) => (hex(0x3B55E6), hex(0x2A44B8)),
      // Warm Studio Amber
      (Self::Ambar, true) => (hex(0xD98B14), hex(0xFFBE4F)),
      (Self::Ambar, false) => (hex(0xB46900), hex(0x8F5300)),
      // Minimal Slate
      (Self::Ardosia, true) => (hex(0x64748B), hex(0xCBD5E1)),
      (Self::Ardosia, false) => (hex(0x334155), hex(0x1E293B)),
    }
  }
}

/// Tokens cromáticos calibrados a partir do sistema de design do ArtCraft Launcher.
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
  pub dark: bool,
  pub bg: Color32,
  pub top_bar: Color32,
  pub surface: Color32,
  pub sunken: Color32,
  pub table_header: Color32,
  pub control: Color32,
  pub hover: Color32,
  pub hover_border: Color32,
  pub pressed: Color32,
  pub selected: Color32,
  pub segment_selected: Color32,
  pub line: Color32,
  pub line_strong: Color32,
  pub table_divider: Color32,
  pub border_top_bar_edge: Color32,
  pub border_nav: Color32,
  pub border_popover: Color32,
  pub ink: Color32,
  pub ink_strong: Color32,
  pub muted: Color32,
  pub faint: Color32,
  pub accent: Color32,
  pub accent_ink: Color32,
  pub accent_fg: Color32,
  pub accent_soft: Color32,
  pub good: Color32,
  pub warn: Color32,
  pub bad: Color32,
  pub danger_hover: Color32,
  pub danger_border: Color32,
  pub toggle_off: Color32,
  pub toggle_knob: Color32,
}

const fn hex(rgb: u32) -> Color32 {
  let [_, r, g, b] = rgb.to_be_bytes();
  Color32::from_rgb(r, g, b)
}

const fn pick(dark: bool, dark_rgb: u32, light_rgb: u32) -> Color32 {
  hex(if dark { dark_rgb } else { light_rgb })
}

pub fn tint(color: Color32, alpha: f32) -> Color32 {
  Color32::from_rgba_unmultiplied(
    color.r(),
    color.g(),
    color.b(),
    (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
  )
}

impl Tokens {
  pub fn criar(modo: ModoTema, acento: Acento) -> Self {
    let dark = modo.escuro();
    let (accent, accent_ink) = acento.cores(dark);
    let accent_soft = tint(accent, if dark { 0.14 } else { 0.10 });
    Self {
      dark,
      bg: pick(dark, 0x0D0E11, 0xF5F6F8),
      top_bar: pick(dark, 0x111216, 0xFFFFFF),
      surface: pick(dark, 0x14161B, 0xFFFFFF),
      sunken: pick(dark, 0x161920, 0xF7F8FA),
      table_header: pick(dark, 0x181B22, 0xF7F8FA),
      control: pick(dark, 0x1B1F27, 0xF7F8FA),
      hover: pick(dark, 0x222733, 0xEEF1F6),
      hover_border: pick(dark, 0x525D70, 0xAEB7C8),
      pressed: pick(dark, 0x161922, 0xE4E8F0),
      selected: pick(dark, 0x1E222D, 0xFFFFFF),
      segment_selected: pick(dark, 0x1E222D, 0xFFFFFF),
      line: pick(dark, 0x2B3039, 0xD3D8E2),
      line_strong: pick(dark, 0x404957, 0xC9D0DD),
      table_divider: pick(dark, 0x222630, 0xE7EBF1),
      border_top_bar_edge: pick(dark, 0x292E37, 0xE1E5EC),
      border_nav: pick(dark, 0x303641, 0xD4D9E2),
      border_popover: pick(dark, 0x363E4D, 0xC2CAD8),
      ink: pick(dark, 0xF2F3F5, 0x1A1D24),
      ink_strong: pick(dark, 0xF2F3F5, 0x1A1D24),
      muted: pick(dark, 0xA0A3AC, 0x5B5F69),
      faint: pick(dark, 0x7D8390, 0x6D717E),
      accent,
      accent_ink,
      accent_fg: Color32::WHITE,
      accent_soft,
      good: pick(dark, 0x3FD6B8, 0x0A7563),
      warn: pick(dark, 0xFFBE4F, 0x9A6100),
      bad: pick(dark, 0xF58F99, 0xB42335),
      danger_hover: pick(dark, 0x2A181C, 0xFDF2F3),
      danger_border: pick(dark, 0x6B2E37, 0xE5B4BC),
      toggle_off: pick(dark, 0x2B3039, 0xCFD5E0),
      toggle_knob: pick(dark, 0xF2F3F5, 0xFFFFFF),
    }
  }

  pub fn hairline(&self) -> Stroke {
    Stroke::new(1.0_f32, self.line)
  }
}

pub fn fam_medium() -> FontFamily {
  FontFamily::Name("figtree-medium".into())
}

pub fn fam_semibold() -> FontFamily {
  FontFamily::Name("figtree-semibold".into())
}

pub fn fam_bold() -> FontFamily {
  FontFamily::Name("figtree-bold".into())
}

/// Instala as fontes estáticas Figtree + JetBrains Mono (OFL) mantendo os fallbacks padrão do egui.
pub fn install_fonts(ctx: &egui::Context) {
  let mut fonts = FontDefinitions::default();

  let default_prop = fonts
    .families
    .get(&FontFamily::Proportional)
    .cloned()
    .unwrap_or_default();
  let default_mono = fonts
    .families
    .get(&FontFamily::Monospace)
    .cloned()
    .unwrap_or_default();

  fonts.font_data.insert(
    "figtree-regular".into(),
    Arc::new(FontData::from_static(include_bytes!(
      "../../../assets/fonts/Figtree-Regular.ttf"
    ))),
  );
  fonts.font_data.insert(
    "figtree-medium".into(),
    Arc::new(FontData::from_static(include_bytes!(
      "../../../assets/fonts/Figtree-Medium.ttf"
    ))),
  );
  fonts.font_data.insert(
    "figtree-semibold".into(),
    Arc::new(FontData::from_static(include_bytes!(
      "../../../assets/fonts/Figtree-SemiBold.ttf"
    ))),
  );
  fonts.font_data.insert(
    "figtree-bold".into(),
    Arc::new(FontData::from_static(include_bytes!(
      "../../../assets/fonts/Figtree-Bold.ttf"
    ))),
  );
  fonts.font_data.insert(
    "jetbrains-mono".into(),
    Arc::new(FontData::from_static(include_bytes!(
      "../../../assets/fonts/JetBrainsMono-Regular.ttf"
    ))),
  );

  let mut prop_chain = vec!["figtree-regular".to_string()];
  prop_chain.extend(default_prop.clone());
  fonts.families.insert(FontFamily::Proportional, prop_chain);

  for (fam, key) in [
    (fam_medium(), "figtree-medium"),
    (fam_semibold(), "figtree-semibold"),
    (fam_bold(), "figtree-bold"),
  ] {
    let mut chain = vec![key.to_string()];
    chain.extend(default_prop.clone());
    fonts.families.insert(fam, chain);
  }

  let mut mono_chain = vec!["jetbrains-mono".to_string()];
  mono_chain.extend(default_mono);
  fonts.families.insert(FontFamily::Monospace, mono_chain);

  ctx.set_fonts(fonts);
}

/// Aplica tokens visuais estilo ArtCraft Launcher (cantos retos, hairlines de 1px, tipografia Figtree).
pub fn apply_theme(ctx: &egui::Context, t: &Tokens) {
  let mut visuals = if t.dark {
    Visuals::dark()
  } else {
    Visuals::light()
  };

  let sq = CornerRadius::ZERO;

  visuals.panel_fill = t.bg;
  visuals.window_fill = t.surface;
  visuals.window_stroke = Stroke::new(1.0_f32, t.border_popover);
  visuals.window_corner_radius = sq;
  visuals.menu_corner_radius = sq;
  visuals.extreme_bg_color = t.sunken;
  visuals.faint_bg_color = t.sunken;
  visuals.code_bg_color = t.sunken;
  visuals.override_text_color = Some(t.ink);
  visuals.hyperlink_color = t.accent_ink;
  visuals.warn_fg_color = t.warn;
  visuals.error_fg_color = t.bad;
  visuals.striped = false;

  visuals.selection.bg_fill = tint(t.accent, if t.dark { 0.30 } else { 0.22 });
  visuals.selection.stroke = Stroke::new(1.0_f32, t.accent);

  visuals.window_shadow = egui::epaint::Shadow::NONE;
  visuals.popup_shadow = egui::epaint::Shadow {
    offset: [0, 6],
    blur: 16,
    spread: 0,
    color: Color32::from_black_alpha(if t.dark { 96 } else { 28 }),
  };

  let w = &mut visuals.widgets;
  w.noninteractive.bg_fill = t.bg;
  w.noninteractive.weak_bg_fill = t.bg;
  w.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.line);
  w.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.muted);
  w.noninteractive.corner_radius = sq;

  w.inactive.bg_fill = t.control;
  w.inactive.weak_bg_fill = t.control;
  w.inactive.bg_stroke = Stroke::new(1.0_f32, t.line_strong);
  w.inactive.fg_stroke = Stroke::new(1.0_f32, t.ink);
  w.inactive.corner_radius = sq;
  w.inactive.expansion = 0.0;

  w.hovered.bg_fill = t.hover;
  w.hovered.weak_bg_fill = t.hover;
  w.hovered.bg_stroke = Stroke::new(1.0_f32, t.hover_border);
  w.hovered.fg_stroke = Stroke::new(1.0_f32, t.ink_strong);
  w.hovered.corner_radius = sq;
  w.hovered.expansion = 0.0;

  w.active.bg_fill = t.pressed;
  w.active.weak_bg_fill = t.pressed;
  w.active.bg_stroke = Stroke::new(1.0_f32, t.accent);
  w.active.fg_stroke = Stroke::new(1.0_f32, t.ink_strong);
  w.active.corner_radius = sq;
  w.active.expansion = 0.0;

  w.open.bg_fill = t.selected;
  w.open.weak_bg_fill = t.selected;
  w.open.bg_stroke = Stroke::new(1.0_f32, t.line_strong);
  w.open.fg_stroke = Stroke::new(1.0_f32, t.ink_strong);
  w.open.corner_radius = sq;
  w.open.expansion = 0.0;

  visuals.button_frame = true;
  visuals.slider_trailing_fill = true;

  ctx.set_visuals(visuals);

  let mut style = (*ctx.style()).clone();
  style
    .text_styles
    .insert(TextStyle::Heading, FontId::new(18.0, fam_bold()));
  style
    .text_styles
    .insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
  style
    .text_styles
    .insert(TextStyle::Button, FontId::new(13.0, fam_semibold()));
  style
    .text_styles
    .insert(TextStyle::Small, FontId::new(11.0, fam_medium()));
  style.text_styles.insert(
    TextStyle::Monospace,
    FontId::new(12.0, FontFamily::Monospace),
  );

  style.spacing.item_spacing = egui::vec2(8.0, 8.0);
  style.spacing.button_padding = egui::vec2(12.0, 6.0);
  style.spacing.interact_size = egui::vec2(32.0, 30.0);
  style.spacing.indent = 16.0;
  style.spacing.combo_width = 210.0;
  style.spacing.slider_width = 160.0;
  style.spacing.slider_rail_height = 4.0;
  style.spacing.scroll.bar_width = 6.0;
  style.spacing.scroll.bar_inner_margin = 2.0;
  style.spacing.scroll.floating = true;

  ctx.set_style(style);
}
