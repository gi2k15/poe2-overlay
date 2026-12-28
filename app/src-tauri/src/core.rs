//! Núcleo do app: estado e regras, sem depender do Tauri. Devolve `Effect`s para a camada Tauri executar.

use crate::config::{Config, FONT_SIZE_RANGE, OPACITY_RANGE};
use crate::hotkeys::{hotkey_label, HotkeyAction};
use crate::layouts::LayoutImage;
use crate::log::{parse_line, LogEvent, LogHistory, World};
use crate::map::{MapRequest, MapState, MapView};
use crate::route::{Areas, Route};
use crate::data::LoadedData;
use crate::full_guide::{build_full_guide, FullGuide, GuideUpdate};
use crate::state::{ClickMode, GuideView, Progress, Tracker};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    EmitView,
    SaveProgress,
    SaveConfig,
    SetEditMode(bool),
    ToggleVisible,
    EmitAppearance,
    ToggleFullGuide { can_show: bool },
    /// Traz as janelas visíveis para a frente do jogo.
    RaiseWindows,
    OpenConfig,
    Quit,
    /// Baixa a rota publicada e entrega o resultado a `on_update_result`.
    UpdateGuides,
    /// Atualiza o menu da bandeja conforme `AppCore::update`.
    SyncTray,
    /// Pede as imagens do mapa (exibida e pré-busca) e reenvia o estado à janela.
    ShowMap,
    /// Só reenvia o estado à janela de mapa.
    EmitMap,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LogStatus {
    Searching,
    NotFound { manual: Option<PathBuf> },
    Watching(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Appearance {
    pub opacity: f64,
    pub font_size: u32,
    pub font_family: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub view: GuideView,
    pub appearance: Appearance,
    pub edit_mode: bool,
    pub visible: bool,
}

pub struct AppCore {
    pub route: Route,
    pub areas: Areas,
    pub tracker: Tracker,
    pub config: Config,
    pub config_writable: bool,
    pub edit_mode: bool,
    /// Conteúdo do guia visível (F10).
    pub visible: bool,
    /// O jogo (ou o próprio app) é a janela ativa. Começa `true`.
    pub game_active: bool,
    /// Dentro do mundo ou nas telas iniciais. Vem do log.
    pub world: World,
    /// `false` quando o progresso existente não pôde ser lido: não sobrescrever nesta sessão.
    pub progress_writable: bool,
    pub log_status: LogStatus,
    pub warnings: Vec<String>,
    pub update: GuideUpdate,
    /// Hash dos dados em uso, comparado com o publicado.
    pub data_hash: String,
    pub map: MapState,
}

impl AppCore {
    pub fn new(route: Route, areas: Areas, progress: Progress, config: Config, config_writable: bool) -> AppCore {
        let tracker = Tracker::new(progress, &route);
        AppCore {
            route,
            areas,
            tracker,
            config,
            config_writable,
            edit_mode: false,
            visible: true,
            game_active: true,
            world: World::default(),
            progress_writable: true,
            log_status: LogStatus::Searching,
            warnings: Vec::new(),
            update: GuideUpdate::None,
            data_hash: String::new(),
            map: MapState::default(),
        }
    }

    /// Visibilidade efetiva do overlay: F10 e (modo edição ou (dentro do mundo e jogo em foco)). Com
    /// `only_when_game_focused = false` o foco é ignorado.
    pub fn effective_visible(&self) -> bool {
        let focused = self.game_active || !self.config.only_when_game_focused;
        // Sem log não dá para saber, e o aviso de que ele não foi encontrado precisa aparecer.
        let in_menu = !self.world.inside() && matches!(self.log_status, LogStatus::Watching(_));
        self.visible && (self.edit_mode || (focused && !in_menu))
    }

    /// Acrescenta `ToggleVisible` se a visibilidade efetiva mudou desde `before`.
    fn visibility_effect(&self, before: bool, effects: &mut Vec<Effect>) {
        if self.effective_visible() != before {
            effects.push(Effect::ToggleVisible);
        }
    }

    /// `SaveConfig` só existe quando o config pode ser gravado.
    fn save_config_effect(&self, effects: &mut Vec<Effect>) {
        if self.config_writable {
            effects.push(Effect::SaveConfig);
        }
    }

    fn changed(changed: bool) -> Vec<Effect> {
        if changed { vec![Effect::EmitView, Effect::SaveProgress] } else { vec![] }
    }

    fn map_images(&self) -> Vec<LayoutImage> {
        self.map.current().map_or_else(Vec::new, |area| self.route.layout_images(area))
    }

    pub fn map_visible(&self) -> bool {
        self.effective_visible() && (self.edit_mode || !self.map_images().is_empty())
    }

    pub fn map_view(&self) -> MapView {
        let mut images = self.map_images();
        let count = images.len();
        let index = self.map.index(count);
        MapView {
            visible: self.map_visible(),
            edit_mode: self.edit_mode,
            opacity: self.config.map.opacity,
            index,
            count,
            hotkey: hotkey_label(&self.config.hotkeys.next_layout),
            image: (count > 0).then(|| images.swap_remove(index)),
        }
    }

    /// A imagem exibida, as outras da área e as das próximas 2 visitas da rota, sem repetir URL.
    pub fn map_request(&self) -> MapRequest {
        let mut request = MapRequest { show: None, urls: Vec::new() };
        if self.map.current().is_none() {
            return request;
        }
        let mut images = self.map_images();
        let index = self.map.index(images.len());
        images.rotate_left(index);
        request.show = images.first().map(|i| i.url.clone());
        let next = self.tracker.cursor().visit + 1;
        let ahead = self.route.visits().into_iter().skip(next).take(2);
        let ahead = ahead.flat_map(|(_, v)| self.route.layout_images(&v.area_id));
        for image in images.into_iter().chain(ahead) {
            if !request.urls.contains(&image.url) {
                request.urls.push(image.url);
            }
        }
        request
    }

    /// Regra única ao trocar de área, abrir o log e aplicar rota.
    fn map_effect(&self, had_image: bool, effects: &mut Vec<Effect>) {
        if !self.map_request().urls.is_empty() {
            effects.push(Effect::ShowMap);
        } else if had_image {
            effects.push(Effect::EmitMap);
        }
    }

    pub fn on_log_line(&mut self, line: &str) -> Vec<Effect> {
        let Some(ev) = parse_line(line) else { return vec![] };
        let before = self.effective_visible();
        self.world.observe(&ev);
        let mut effects = Self::changed(self.tracker.apply(&ev, &self.route, &self.areas));
        self.visibility_effect(before, &mut effects);
        // Depois do `apply`, que move o cursor usado na pré-busca.
        if let LogEvent::AreaGenerated { area_id, seed, .. } = &ev {
            let had_image = !self.map_images().is_empty();
            self.map.enter(area_id, seed, &self.areas);
            self.map_effect(had_image, &mut effects);
        }
        effects
    }

    /// O log foi encontrado; `history` resume o que já estava escrito nele.
    pub fn on_log_opened(&mut self, path: PathBuf, history: LogHistory) -> Vec<Effect> {
        let before = self.effective_visible();
        self.world = history.world;
        let learned = history.last_level_up.is_some_and(|(name, level)| self.tracker.learn_character(&name, level));
        let status = LogStatus::Watching(path);
        let mut effects = Self::changed(learned);
        if self.log_status != status {
            self.log_status = status;
            if !learned {
                effects.push(Effect::EmitView);
            }
        }
        self.visibility_effect(before, &mut effects);
        let had_image = !self.map_images().is_empty();
        match &history.last_area {
            Some((area_id, seed)) => self.map.enter(area_id, seed, &self.areas),
            None => self.map.clear(),
        }
        self.map_effect(had_image, &mut effects);
        effects
    }

    pub fn on_action(&mut self, a: HotkeyAction) -> Vec<Effect> {
        match a {
            HotkeyAction::StepNext => Self::changed(self.tracker.step_next(&self.route)),
            HotkeyAction::StepPrev => Self::changed(self.tracker.step_prev(&self.route)),
            HotkeyAction::ToggleEdit => vec![Effect::SetEditMode(!self.edit_mode)],
            HotkeyAction::ExitEdit if self.edit_mode => vec![Effect::SetEditMode(false)],
            HotkeyAction::ExitEdit => vec![],
            HotkeyAction::ToggleVisible => {
                self.visible = !self.visible;
                // Ocultar sai do modo edição, senão o Esc global ficaria preso com a janela invisível.
                if !self.visible && self.edit_mode {
                    vec![Effect::ToggleVisible, Effect::SetEditMode(false)]
                } else {
                    vec![Effect::ToggleVisible]
                }
            }
            HotkeyAction::ToggleFullGuide => vec![Effect::ToggleFullGuide { can_show: self.game_active || !self.config.only_when_game_focused }],
            HotkeyAction::GameActive(active) if active != self.game_active => {
                self.game_active = active;
                let mut effects = vec![Effect::ToggleVisible];
                // Alguns compositores sobem o jogo quando ele ganha foco.
                if active {
                    effects.push(Effect::RaiseWindows);
                }
                effects
            }
            HotkeyAction::GameActive(_) => vec![],
            // Clicar na bandeja pode tirar o foco do jogo; por isso não exige `game_active`.
            HotkeyAction::TrayFullGuide => vec![Effect::ToggleFullGuide { can_show: true }],
            HotkeyAction::OpenConfig => vec![Effect::OpenConfig],
            // Sair do modo edição salva a geometria do overlay.
            HotkeyAction::Quit if self.edit_mode => vec![Effect::SetEditMode(false), Effect::Quit],
            HotkeyAction::Quit => vec![Effect::Quit],
            HotkeyAction::NextLayout => {
                let count = self.map_images().len();
                if count == 0 || !self.map_visible() {
                    return vec![];
                }
                self.map.advance(count);
                vec![Effect::ShowMap]
            }
            HotkeyAction::UpdateGuides => match self.update {
                GuideUpdate::Available | GuideUpdate::Failed => {
                    self.update = GuideUpdate::Applying;
                    vec![Effect::EmitView, Effect::SyncTray, Effect::UpdateGuides]
                }
                GuideUpdate::None | GuideUpdate::Applying => vec![],
            },
        }
    }

    /// A consulta achou uma rota publicada diferente da que está em uso.
    pub fn on_update_available(&mut self) -> Vec<Effect> {
        self.update = GuideUpdate::Available;
        vec![Effect::EmitView, Effect::SyncTray]
    }

    /// Fim do download. `Ok(None)`: o publicado já é o que está em uso.
    pub fn on_update_result(&mut self, r: Result<Option<LoadedData>, String>) -> Vec<Effect> {
        let mut effects = vec![Effect::EmitView];
        // Só há o que refazer no mapa quando a rota é trocada.
        let mut had_image = None;
        match r {
            Ok(Some(data)) => {
                had_image = Some(!self.map_images().is_empty());
                let remembered = self.map.remembered().map(str::to_string);
                if remembered.is_some_and(|a| self.route.layout_images(&a) != data.route.layout_images(&a)) {
                    self.map.reset();
                }
                self.tracker.change_route(&data.route);
                self.route = data.route;
                self.areas = data.areas;
                self.data_hash = data.content_hash;
                self.update = GuideUpdate::None;
                effects.push(Effect::SaveProgress);
            }
            Ok(None) => self.update = GuideUpdate::None,
            Err(_) => self.update = GuideUpdate::Failed,
        }
        effects.push(Effect::SyncTray);
        if let Some(had_image) = had_image {
            self.map_effect(had_image, &mut effects);
        }
        effects
    }

    pub fn set_appearance(&mut self, opacity: f64, font_size: u32) -> Vec<Effect> {
        let opacity = if opacity.is_nan() {
            *OPACITY_RANGE.end()
        } else {
            opacity.clamp(*OPACITY_RANGE.start(), *OPACITY_RANGE.end())
        };
        self.config.guide.opacity = opacity;
        self.config.font_size = font_size.clamp(*FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end());
        let mut effects = vec![Effect::EmitAppearance];
        self.save_config_effect(&mut effects);
        effects
    }

    pub fn set_guide_geometry(&mut self, x: i32, y: i32, width: u32, height: u32) -> Vec<Effect> {
        let g = &mut self.config.guide;
        g.x = Some(x);
        g.y = Some(y);
        g.width = width;
        g.height = height;
        let mut effects = Vec::new();
        self.save_config_effect(&mut effects);
        effects
    }

    pub fn set_map_geometry(&mut self, x: i32, y: i32, width: u32, height: u32) -> Vec<Effect> {
        let g = &mut self.config.map;
        g.x = Some(x);
        g.y = Some(y);
        g.width = width;
        g.height = height;
        let mut effects = Vec::new();
        self.save_config_effect(&mut effects);
        effects
    }

    pub fn set_full_guide_geometry(&mut self, x: i32, y: i32, width: u32, height: u32) -> Vec<Effect> {
        let g = &mut self.config.full_guide_window;
        if (g.x, g.y, g.width, g.height) == (Some(x), Some(y), width, height) {
            return Vec::new();
        }
        g.x = Some(x);
        g.y = Some(y);
        g.width = width;
        g.height = height;
        let mut effects = Vec::new();
        self.save_config_effect(&mut effects);
        effects
    }

    pub fn select_character(&mut self, name: &str) -> Vec<Effect> {
        Self::changed(self.tracker.select_character(name))
    }

    pub fn add_warning(&mut self, msg: String) -> Vec<Effect> {
        self.warnings.push(msg);
        vec![Effect::EmitView]
    }

    pub fn set_log_status(&mut self, s: LogStatus) -> Vec<Effect> {
        if self.log_status == s {
            return vec![];
        }
        let before = self.effective_visible();
        self.log_status = s;
        let mut effects = vec![Effect::EmitView];
        self.visibility_effect(before, &mut effects);
        effects
    }

    pub fn full_guide(&self) -> FullGuide {
        let mut g = build_full_guide(&self.route, &self.areas, self.tracker.cursor(), self.tracker.character(), self.tracker.done());
        g.hotkey_hint = format!(
            "{} fecha · Clique vai ao passo · Ctrl+clique conclui · Shift+clique conclui até aqui",
            hotkey_label(&self.config.hotkeys.full_guide)
        );
        g.update = self.update;
        g
    }

    /// Clique num passo do guia completo.
    pub fn click_step(&mut self, visit: usize, step: usize, mode: ClickMode) -> Result<Vec<Effect>, String> {
        let changed = self.tracker.click_step(visit, step, mode, &self.route)?;
        Ok(Self::changed(changed))
    }

    pub fn view(&self) -> GuideView {
        let mut v = self.tracker.view(&self.route, &self.areas);
        let h = &self.config.hotkeys;
        v.hotkey_hint = format!(
            "{} avança · {} volta · {} edição · {} guia completo",
            hotkey_label(&h.step_next),
            hotkey_label(&h.step_prev),
            hotkey_label(&h.edit_mode),
            hotkey_label(&h.full_guide)
        );
        let mut parts: Vec<String> = Vec::new();
        match &self.log_status {
            LogStatus::Watching(_) => {}
            LogStatus::Searching => parts.push("Procurando o Client.txt do PoE2…".into()),
            LogStatus::NotFound { manual: None } => parts.push(
                "Client.txt não encontrado. Defina log_path em ~/.config/poe2-overlay/config.toml.".into(),
            ),
            LogStatus::NotFound { manual: Some(p) } => {
                parts.push(format!("Client.txt não encontrado em {}.", p.display()))
            }
        }
        if !self.config_writable {
            parts.push("config.toml inválido; usando padrões e sem salvar mudanças.".into());
        }
        match self.update {
            GuideUpdate::None => {}
            GuideUpdate::Available => parts.push(format!(
                "Há uma versão nova dos guias. Clique em Atualizar guias no guia completo ({}) ou na bandeja.",
                hotkey_label(&h.full_guide)
            )),
            GuideUpdate::Applying => parts.push("Atualizando os guias…".into()),
            GuideUpdate::Failed => parts.push("Não foi possível atualizar os guias. Tente de novo.".into()),
        }
        parts.extend(self.warnings.iter().cloned());
        v.notice = if parts.is_empty() { None } else { Some(parts.join("\n")) };
        v
    }

    pub fn appearance(&self) -> Appearance {
        Appearance {
            opacity: self.config.guide.opacity,
            font_size: self.config.font_size,
            font_family: self.config.font_family.clone(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            view: self.view(),
            appearance: self.appearance(),
            edit_mode: self.edit_mode,
            visible: self.effective_visible(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapRequest;
    use crate::state::Cursor;
    use crate::route::load_sample;

    fn core_with(writable: bool) -> AppCore {
        let (route, areas) = load_sample();
        AppCore::new(route, areas, Progress::default(), Config::default(), writable)
    }
    fn core() -> AppCore { core_with(true) }

    const GEN: &str = "2024/12/01 10:00:00 123 abc [DEBUG Client 1] Generating level 1 area \"G1_2\" with seed 1";

    #[test] fn full_guide_toggle_carries_can_show() {
        let mut c = core();
        assert_eq!(c.on_action(HotkeyAction::ToggleFullGuide), vec![Effect::ToggleFullGuide { can_show: true }]);
        leave_game(&mut c);
        assert_eq!(c.on_action(HotkeyAction::ToggleFullGuide), vec![Effect::ToggleFullGuide { can_show: false }]);
        c.config.only_when_game_focused = false;
        assert_eq!(c.on_action(HotkeyAction::ToggleFullGuide), vec![Effect::ToggleFullGuide { can_show: true }]);
        assert!(c.visible); assert!(!c.edit_mode);
    }

    #[test] fn game_focus_raises_windows() {
        let mut c = core();
        assert_eq!(c.on_action(HotkeyAction::GameActive(false)), vec![Effect::ToggleVisible]);
        assert_eq!(c.on_action(HotkeyAction::GameActive(true)), vec![Effect::ToggleVisible, Effect::RaiseWindows]);
        assert_eq!(c.on_action(HotkeyAction::GameActive(true)), vec![]);
    }

    #[test] fn raise_also_without_focus_option() {
        let mut c = core();
        c.config.only_when_game_focused = false;
        c.on_action(HotkeyAction::GameActive(false));
        assert!(c.effective_visible());
        assert!(c.on_action(HotkeyAction::GameActive(true)).contains(&Effect::RaiseWindows));
    }

    const LOGIN: &str = "2026/12/12 09:32:52 1 4f3e486a [INFO Client 316] Async connecting to sao.login.pathofexile2.com:21271";
    const LEVEL: &str = "2026/12/23 17:56:56 1 3ef23181 [INFO Client 316] : Lairrei (Deadeye) is now level 37";

    fn open_log(c: &mut AppCore, lines: &[&str]) -> Vec<Effect> {
        let mut h = LogHistory::default();
        lines.iter().for_each(|l| h.observe(l));
        c.on_log_opened("/x/Client.txt".into(), h)
    }

    #[test] fn overlay_only_inside_the_game_world() {
        let mut c = core();
        assert!(open_log(&mut c, &[GEN, LOGIN]).contains(&Effect::ToggleVisible));
        assert!(!c.effective_visible());
        assert!(c.on_log_line(GEN).contains(&Effect::ToggleVisible));
        assert!(c.effective_visible());
        // Trocar de zona não pisca o overlay.
        assert!(!c.on_log_line(&GEN.replace("G1_2", "G1_4")).contains(&Effect::ToggleVisible));
        assert_eq!(c.on_log_line(LOGIN), vec![Effect::ToggleVisible]);
        assert!(!c.effective_visible());
        assert_eq!(c.on_log_line(LOGIN), vec![]);
    }

    #[test] fn exit_to_main_menu_hides_even_if_the_app_opens_between_the_two_lines() {
        let scene = |s: &str| format!("2026/12/24 09:42:54 1 775ae813 [INFO Client 320] [SCENE] Set Source [{s}]");
        let mut c = core();
        open_log(&mut c, &[GEN, &scene("Sandswept Marsh"), &scene("(null)")]);
        assert!(c.effective_visible());
        assert_eq!(c.on_log_line(&scene("(unknown)")), vec![Effect::ToggleVisible]);
        assert!(!c.effective_visible());
    }

    #[test] fn app_opened_mid_game_shows_overlay() {
        let mut c = core();
        open_log(&mut c, &[LOGIN, GEN]);
        assert!(c.effective_visible());
    }

    #[test] fn menu_hides_even_without_focus_option_but_edit_mode_shows() {
        let mut c = core();
        c.config.only_when_game_focused = false;
        open_log(&mut c, &[LOGIN]);
        assert!(!c.effective_visible());
        c.edit_mode = true;
        assert!(c.effective_visible());
    }

    #[test] fn missing_log_notice_stays_visible() {
        let mut c = core();
        c.set_log_status(LogStatus::NotFound { manual: None });
        assert!(c.effective_visible());
        // Perder o log depois de estar no menu volta a mostrar o aviso.
        open_log(&mut c, &[LOGIN]);
        assert!(c.set_log_status(LogStatus::NotFound { manual: None }).contains(&Effect::ToggleVisible));
        assert!(c.effective_visible());
    }

    #[test] fn old_log_reveals_the_last_character() {
        let mut c = core();
        let fx = open_log(&mut c, &[&LEVEL.replace("Lairrei", "Outro"), LEVEL, LOGIN]);
        assert!(fx.contains(&Effect::EmitView) && fx.contains(&Effect::SaveProgress));
        assert_eq!(c.view().character.as_deref(), Some("Lairrei"));
        assert_eq!(c.view().char_level, Some(37));
        // Reabrir o mesmo log não muda nada.
        assert_eq!(open_log(&mut c, &[LEVEL, LOGIN]), vec![]);
    }

    #[test] fn tray_full_guide_opens_without_game_focus() {
        let mut c = core();
        leave_game(&mut c);
        assert_eq!(c.on_action(HotkeyAction::TrayFullGuide), vec![Effect::ToggleFullGuide { can_show: true }]);
    }

    #[test] fn quit_leaves_edit_mode_first() {
        let mut c = core();
        assert_eq!(c.on_action(HotkeyAction::Quit), vec![Effect::Quit]);
        c.edit_mode = true;
        assert_eq!(c.on_action(HotkeyAction::Quit), vec![Effect::SetEditMode(false), Effect::Quit]);
    }

    #[test] fn click_step_marks_and_saves() {
        let mut c = core();
        assert_eq!(c.click_step(2, 0, ClickMode::DoneUpTo), Ok(vec![Effect::EmitView, Effect::SaveProgress]));
        assert_eq!(c.view().zone_name, "Mud Burrow");
        assert_eq!(c.full_guide().cursor, Cursor { visit: 2, step: 1 });
    }
    #[test] fn click_step_invalid_is_error_without_effects() {
        let mut c = core(); assert!(c.click_step(5, 0, ClickMode::Go).is_err()); assert!(c.click_step(0, 9, ClickMode::Done).is_err());
        assert_eq!(c.tracker.cursor(), Cursor { visit: 0, step: 0 });
    }
    #[test]
    fn full_guide_hint_uses_config_key() {
        let mut c = core();
        assert_eq!(c.full_guide().hotkey_hint, "F11 fecha · Clique vai ao passo · Ctrl+clique conclui · Shift+clique conclui até aqui");
        c.config.hotkeys.full_guide = "F7".into();
        assert!(c.full_guide().hotkey_hint.starts_with("F7 fecha"));
    }
    #[test] fn full_guide_has_whole_route() { assert_eq!(core().full_guide().acts[0].visits.len(), 5); }

    #[test]
    fn log_line_moves_and_saves() {
        let mut c = core();
        assert_eq!(c.on_log_line(GEN), vec![Effect::EmitView, Effect::SaveProgress]);
        assert_eq!(c.view().zone_name, "Clearfell");
    }

    #[test]
    fn irrelevant_line_has_no_effect() {
        let mut c = core();
        assert_eq!(c.on_log_line("linha qualquer"), vec![]);
    }

    #[test]
    fn toggle_edit_and_exit() {
        let mut c = core();
        assert_eq!(c.on_action(HotkeyAction::ExitEdit), vec![]);
        assert_eq!(c.on_action(HotkeyAction::ToggleEdit), vec![Effect::SetEditMode(true)]);
        c.edit_mode = true;
        assert_eq!(c.on_action(HotkeyAction::ExitEdit), vec![Effect::SetEditMode(false)]);
        c.edit_mode = false;
        assert_eq!(c.on_action(HotkeyAction::ExitEdit), vec![]);
    }

    #[test]
    fn hiding_in_edit_mode_exits_edit() {
        let mut c = core();
        c.edit_mode = true;
        assert_eq!(c.on_action(HotkeyAction::ToggleVisible), vec![Effect::ToggleVisible, Effect::SetEditMode(false)]);
        assert!(!c.visible);
        // Mostrar de novo não mexe no modo edição.
        c.edit_mode = true;
        assert_eq!(c.on_action(HotkeyAction::ToggleVisible), vec![Effect::ToggleVisible]);
        assert!(c.visible);
    }

    fn leave_game(c: &mut AppCore) {
        assert_eq!(c.on_action(HotkeyAction::GameActive(false)), vec![Effect::ToggleVisible]);
    }

    #[test]
    fn leaving_game_hides_and_returning_shows() {
        let mut c = core();
        assert!(c.game_active && c.effective_visible());
        leave_game(&mut c);
        assert!(!c.effective_visible());
        assert_eq!(c.on_action(HotkeyAction::GameActive(true)), vec![Effect::ToggleVisible, Effect::RaiseWindows]);
        assert!(c.effective_visible());
        assert_eq!(c.on_action(HotkeyAction::GameActive(true)), vec![]);
    }

    #[test]
    fn f10_hidden_stays_hidden_on_return_to_game() {
        let mut c = core();
        c.on_action(HotkeyAction::ToggleVisible);
        leave_game(&mut c);
        c.on_action(HotkeyAction::GameActive(true));
        assert!(!c.effective_visible());
    }

    #[test]
    fn edit_mode_stays_visible_without_game() {
        let mut c = core();
        leave_game(&mut c);
        c.edit_mode = true;
        assert!(c.effective_visible());
        c.edit_mode = false;
        assert!(!c.effective_visible());
    }

    #[test]
    fn snapshot_reflects_game_inactive() {
        let mut c = core();
        assert!(c.snapshot().visible);
        leave_game(&mut c);
        assert!(!c.snapshot().visible);
    }

    #[test]
    fn focus_flag_off_ignores_game_state() {
        let mut c = core();
        c.config.only_when_game_focused = false;
        leave_game(&mut c);
        assert!(c.effective_visible());
    }

    #[test]
    fn step_actions() {
        let mut c = core();
        assert_eq!(c.on_action(HotkeyAction::StepNext), vec![Effect::EmitView, Effect::SaveProgress]);
        assert_eq!(c.tracker.cursor().step, 1);
        assert_eq!(c.on_action(HotkeyAction::StepPrev), vec![Effect::EmitView, Effect::SaveProgress]);
        assert_eq!(c.on_action(HotkeyAction::StepPrev), vec![]);
        assert_eq!(c.on_action(HotkeyAction::ToggleVisible), vec![Effect::ToggleVisible]);
        assert_eq!(c.on_action(HotkeyAction::NextLayout), vec![]);
    }

    #[test]
    fn hotkey_hint_in_view() {
        assert_eq!(core().view().hotkey_hint, "Alt+↓ avança · Alt+↑ volta · F9 edição · F11 guia completo");
    }

    #[test]
    fn log_not_found_sets_notice() {
        let mut c = core();
        assert_eq!(c.view().notice.as_deref(), Some("Procurando o Client.txt do PoE2…"));
        assert_eq!(c.set_log_status(LogStatus::NotFound { manual: None }), vec![Effect::EmitView]);
        assert_eq!(
            c.view().notice.as_deref(),
            Some("Client.txt não encontrado. Defina log_path em ~/.config/poe2-overlay/config.toml.")
        );
        assert_eq!(c.set_log_status(LogStatus::NotFound { manual: None }), vec![]);
        c.set_log_status(LogStatus::NotFound { manual: Some("/x/Client.txt".into()) });
        assert_eq!(c.view().notice.as_deref(), Some("Client.txt não encontrado em /x/Client.txt."));
        c.set_log_status(LogStatus::Watching("/x/Client.txt".into()));
        assert_eq!(c.view().notice, None);
    }

    #[test]
    fn save_config_skipped_when_config_invalid() {
        let mut c = core_with(false);
        assert_eq!(c.set_appearance(0.5, 16), vec![Effect::EmitAppearance]);
        assert_eq!(c.set_guide_geometry(1, 2, 300, 400), vec![]);
        assert_eq!(
            c.view().notice.as_deref(),
            Some("Procurando o Client.txt do PoE2…\nconfig.toml inválido; usando padrões e sem salvar mudanças.")
        );
    }

    #[test]
    fn appearance_is_clamped() {
        let mut c = core();
        assert_eq!(c.set_appearance(2.0, 99), vec![Effect::EmitAppearance, Effect::SaveConfig]);
        let a = c.appearance();
        assert_eq!((a.opacity, a.font_size), (1.0, 24));
        assert_eq!(a.font_family, Config::default().font_family);
    }

    #[test]
    fn guide_geometry_is_saved() {
        let mut c = core();
        assert_eq!(c.set_guide_geometry(1, 2, 300, 400), vec![Effect::SaveConfig]);
        let g = &c.config.guide;
        assert_eq!((g.x, g.y, g.width, g.height), (Some(1), Some(2), 300, 400));
    }

    #[test]
    fn full_guide_geometry_is_saved_once() {
        let mut c = core();
        assert_eq!(c.set_full_guide_geometry(1, 2, 500, 600), vec![Effect::SaveConfig]);
        assert_eq!(c.set_full_guide_geometry(1, 2, 500, 600), vec![]);
        let g = &c.config.full_guide_window;
        assert_eq!((g.x, g.y, g.width, g.height), (Some(1), Some(2), 500, 600));
        assert_eq!(c.config.guide.x, None);
    }

    #[test]
    fn map_geometry_is_saved() {
        let mut c = core();
        let guide = c.config.guide.clone();
        assert_eq!(c.set_map_geometry(1, 2, 500, 400), vec![Effect::SaveConfig]);
        let g = &c.config.map;
        assert_eq!((g.x, g.y, g.width, g.height), (Some(1), Some(2), 500, 400));
        assert_eq!(c.config.guide, guide);
        assert_eq!(core_with(false).set_map_geometry(1, 2, 500, 400), vec![]);
    }

    /// Rota de exemplo com uma zona nova antes de todas.
    fn new_data() -> LoadedData {
        let mut v: serde_json::Value = serde_json::from_str(include_str!("../tests/fixtures/route-sample.json")).unwrap();
        let mut zone = v["acts"][0]["zones"][0].clone();
        zone["areaId"] = "G1_4".into();
        v["acts"][0]["zones"].as_array_mut().unwrap().insert(0, zone);
        let (_, areas) = load_sample();
        LoadedData {
            route: crate::route::parse_route(&v.to_string()).unwrap(),
            areas,
            from_cache: true,
            content_hash: "novo".into(),
        }
    }

    /// Núcleo com o download em andamento.
    fn applying() -> AppCore {
        let mut c = core();
        c.set_log_status(LogStatus::Watching("/x".into()));
        c.data_hash = "velho".into();
        c.on_update_available();
        c.on_action(HotkeyAction::UpdateGuides);
        c
    }

    #[test] fn update_only_starts_when_available_and_only_once() {
        let mut c = core();
        assert_eq!(c.on_action(HotkeyAction::UpdateGuides), vec![]);
        assert_eq!(c.on_update_available(), vec![Effect::EmitView, Effect::SyncTray]);
        assert_eq!(c.on_action(HotkeyAction::UpdateGuides),
                   vec![Effect::EmitView, Effect::SyncTray, Effect::UpdateGuides]);
        assert_eq!(c.on_action(HotkeyAction::UpdateGuides), vec![]);
        assert_eq!(c.full_guide().update, GuideUpdate::Applying);
        assert!(c.view().notice.unwrap().contains("Atualizando os guias…"));
    }

    #[test] fn failed_update_keeps_route_and_progress_and_can_retry() {
        let mut c = applying();
        let progress = c.tracker.progress().clone();
        let visits = c.route.visits().len();
        assert_eq!(c.on_update_result(Err("sem rede".into())), vec![Effect::EmitView, Effect::SyncTray]);
        assert_eq!(c.update, GuideUpdate::Failed);
        assert_eq!(c.route.visits().len(), visits);
        assert_eq!(c.tracker.progress(), &progress);
        assert_eq!(c.data_hash, "velho");
        assert_eq!(c.view().notice.as_deref(), Some("Não foi possível atualizar os guias. Tente de novo."));
        assert!(c.on_action(HotkeyAction::UpdateGuides).contains(&Effect::UpdateGuides));
    }

    #[test] fn applied_update_swaps_route_and_clears_notice() {
        let mut c = applying();
        c.click_step(2, 0, ClickMode::Go).unwrap();
        assert_eq!(c.view().notice.as_deref(), Some("Atualizando os guias…"));
        assert_eq!(c.on_update_result(Ok(Some(new_data()))),
                   vec![Effect::EmitView, Effect::SaveProgress, Effect::SyncTray]);
        assert_eq!(c.route.visits().len(), 6);
        assert!(c.areas.get("G1_4").is_some());
        assert_eq!(c.data_hash, "novo");
        assert_eq!(c.tracker.cursor(), Cursor { visit: 3, step: 0 });
        assert_eq!(c.update, GuideUpdate::None);
        assert_eq!(c.view().notice, None);
    }

    #[test] fn update_no_longer_needed_clears_notice() {
        let mut c = applying();
        assert_eq!(c.on_update_result(Ok(None)), vec![Effect::EmitView, Effect::SyncTray]);
        assert_eq!(c.update, GuideUpdate::None);
        assert_eq!(c.view().notice, None);
    }

    #[test] fn available_update_shows_in_both_windows() {
        let mut c = core();
        c.set_log_status(LogStatus::Watching("/x".into()));
        c.on_update_available();
        assert_eq!(c.full_guide().update, GuideUpdate::Available);
        assert_eq!(c.view().notice.as_deref(),
                   Some("Há uma versão nova dos guias. Clique em Atualizar guias no guia completo (F11) ou na bandeja."));
    }

    #[test]
    fn warnings_are_appended_to_notice() {
        let mut c = core();
        c.set_log_status(LogStatus::Watching("/x".into()));
        c.warnings.push("aviso".into());
        assert_eq!(c.view().notice.as_deref(), Some("aviso"));
    }

    #[test]
    fn add_warning_shows_in_notice() {
        let mut c = core();
        c.set_log_status(LogStatus::Watching("/x".into()));
        assert_eq!(c.add_warning("Rota atualizada (versão do jogo 9); reinicie para aplicar".into()), vec![Effect::EmitView]);
        assert_eq!(c.view().notice.as_deref(), Some("Rota atualizada (versão do jogo 9); reinicie para aplicar"));
    }

    /// Rota de exemplo com layouts: `G1_2` = a, b; `G1_3` = c; `G1_4` = d.
    fn map_route(areas: &[(&str, &[&str])]) -> Route {
        let mut v: serde_json::Value = serde_json::from_str(include_str!("../tests/fixtures/route-sample.json")).unwrap();
        let areas: serde_json::Map<_, _> = areas
            .iter()
            .map(|(id, names)| {
                let images: Vec<String> = names.iter().map(|n| format!("{n}.png")).collect();
                (id.to_string(), serde_json::json!({ "source": "s", "images": images }))
            })
            .collect();
        v["layouts"] = serde_json::json!({
            "sources": { "s": { "repo": "a/b", "commit": "0123456789abcdef0123456789abcdef01234567",
                "basePath": "base", "credit": "crédito", "outdated": false } },
            "areas": areas,
        });
        crate::route::parse_route(&v.to_string()).unwrap()
    }

    const MAPS: &[(&str, &[&str])] = &[("G1_2", &["a", "b"]), ("G1_3", &["c"]), ("G1_4", &["d"])];

    fn core_with_maps() -> AppCore {
        let (_, areas) = load_sample();
        let mut c = AppCore::new(map_route(MAPS), areas, Progress::default(), Config::default(), true);
        c.set_log_status(LogStatus::Watching("/x/Client.txt".into()));
        c
    }

    fn url(name: &str) -> String {
        format!("https://raw.githubusercontent.com/a/b/0123456789abcdef0123456789abcdef01234567/base/{name}.png")
    }

    fn request(show: Option<&str>, urls: &[&str]) -> MapRequest {
        MapRequest { show: show.map(url), urls: urls.iter().map(|n| url(n)).collect() }
    }

    fn gen_line(area: &str, seed: u32) -> String {
        GEN.replace("G1_2", area).replace("seed 1", &format!("seed {seed}"))
    }

    fn enter(c: &mut AppCore, area: &str, seed: u32) -> Vec<Effect> {
        c.on_log_line(&gen_line(area, seed))
    }

    fn apply_route(c: &mut AppCore, route: Route) -> Vec<Effect> {
        let (_, areas) = load_sample();
        c.on_update_result(Ok(Some(LoadedData { route, areas, from_cache: true, content_hash: "novo".into() })))
    }

    #[test]
    fn entering_a_zone_requests_its_images_first() {
        let mut c = core_with_maps();
        assert!(enter(&mut c, "G1_2", 1).contains(&Effect::ShowMap));
        assert_eq!(c.map_request(), request(Some("a"), &["a", "b", "c"]));
        assert!(c.map_visible());
        let v = c.map_view();
        assert_eq!((v.visible, v.edit_mode, v.index, v.count), (true, false, 0, 2));
        assert_eq!((v.hotkey.as_str(), v.opacity), ("Alt+→", 0.82));
        assert_eq!(v.image.unwrap().url, url("a"));
    }

    #[test]
    fn next_layout_cycles() {
        let mut c = core_with_maps();
        enter(&mut c, "G1_2", 1);
        assert_eq!(c.on_action(HotkeyAction::NextLayout), vec![Effect::ShowMap]);
        assert_eq!(c.map_view().index, 1);
        assert_eq!(c.map_request(), request(Some("b"), &["b", "a", "c"]));
        c.on_action(HotkeyAction::NextLayout);
        assert_eq!(c.map_view().index, 0);
        enter(&mut c, "G1_3", 1);
        assert_eq!(c.on_action(HotkeyAction::NextLayout), vec![Effect::ShowMap]);
        assert_eq!(c.map_view().index, 0);
    }

    #[test]
    fn next_layout_needs_a_visible_map() {
        let blocked = |c: &mut AppCore| {
            assert_eq!(c.on_action(HotkeyAction::NextLayout), vec![]);
            assert_eq!(c.map.index(2), 0);
        };
        let mut c = core_with_maps();
        enter(&mut c, "G1_1", 1);
        blocked(&mut c);
        enter(&mut c, "G1_2", 1);
        enter(&mut c, "G1_town", 1);
        blocked(&mut c);
        enter(&mut c, "G1_2", 1);
        c.on_action(HotkeyAction::ToggleVisible);
        blocked(&mut c);
        c.on_action(HotkeyAction::ToggleVisible);
        leave_game(&mut c);
        blocked(&mut c);
    }

    #[test]
    fn choice_belongs_to_the_instance() {
        let mut c = core_with_maps();
        let choose = |c: &mut AppCore| {
            enter(c, "G1_2", 1);
            c.on_action(HotkeyAction::NextLayout);
            assert_eq!(c.map_view().index, 1);
        };
        choose(&mut c);
        enter(&mut c, "G1_town", 9);
        enter(&mut c, "G1_2", 1);
        assert_eq!(c.map_view().index, 1);
        enter(&mut c, "G1_2", 2);
        assert_eq!(c.map_view().index, 0);
        choose(&mut c);
        enter(&mut c, "G1_3", 1);
        enter(&mut c, "G1_2", 1);
        assert_eq!(c.map_view().index, 0);
    }

    #[test]
    fn town_clears_the_area() {
        let mut c = core_with_maps();
        for town in ["G1_town", "HideoutShoreline"] {
            enter(&mut c, "G1_2", 1);
            assert!(enter(&mut c, town, 1).contains(&Effect::EmitMap), "{town}");
            assert_eq!(c.map.current(), None);
            assert!(!c.map_visible());
        }
    }

    #[test]
    fn zone_without_map_still_prefetches() {
        let mut c = core_with_maps();
        assert!(enter(&mut c, "G1_1", 1).contains(&Effect::ShowMap));
        assert_eq!(c.map_request(), request(None, &["a", "b", "c"]));
        assert!(!c.map_visible());
    }

    #[test]
    fn edit_mode_shows_the_empty_frame() {
        let mut c = core_with_maps();
        c.edit_mode = true;
        assert!(c.map_visible());
        assert_eq!(c.map_view().image, None);
        c.visible = false;
        assert!(!c.map_visible());
    }

    #[test]
    fn opening_mid_zone_shows_the_map() {
        let mut c = core_with_maps();
        assert!(open_log(&mut c, &[GEN]).contains(&Effect::ShowMap));
        assert_eq!(c.map.current(), Some("G1_2"));
        c.on_action(HotkeyAction::NextLayout);
        assert!(open_log(&mut c, &[GEN]).contains(&Effect::ShowMap));
        assert_eq!(c.map_view().index, 1);
        assert!(open_log(&mut c, &[GEN, &gen_line("G1_town", 1)]).contains(&Effect::EmitMap));
        assert_eq!(c.map.current(), None);
        open_log(&mut c, &[GEN]);
        open_log(&mut c, &[LOGIN]);
        assert_eq!(c.map.current(), None);
    }

    #[test]
    fn new_route_resets_only_when_images_changed() {
        let mut c = core_with_maps();
        enter(&mut c, "G1_2", 1);
        c.on_action(HotkeyAction::NextLayout);
        assert!(apply_route(&mut c, map_route(MAPS)).contains(&Effect::ShowMap));
        assert_eq!(c.map_view().index, 1);
        let fx = apply_route(&mut c, map_route(&[("G1_2", &["a", "e"])]));
        assert_eq!(fx.last(), Some(&Effect::ShowMap));
        assert_eq!(c.map_view().index, 0);

        c.on_action(HotkeyAction::NextLayout);
        enter(&mut c, "G1_town", 1);
        apply_route(&mut c, map_route(&[("G1_2", &["a", "b"])]));
        enter(&mut c, "G1_2", 1);
        assert_eq!(c.map_view().index, 0);

        let fx = apply_route(&mut c, load_sample().0);
        assert_eq!(fx.last(), Some(&Effect::EmitMap));
        assert!(!c.map_visible());
    }
}
