#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod charts;
mod diagnostics;
mod network;
mod privileges;
mod settings;
mod topology;
mod traffic;
mod tray;

use charts::{PURPLE, TEAL};
use iced::{
    Color, Element, Fill, Font, Subscription, Task, Theme,
    widget::{
        self, Space, button, canvas, column, container, pane_grid, pick_list, row, scrollable,
        text, text_input,
    },
    window,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
const BG: Color = Color::from_rgb(0.047, 0.063, 0.090);
const SURFACE: Color = Color::from_rgb(0.075, 0.094, 0.129);
const BORDER: Color = Color::from_rgb(0.15, 0.19, 0.25);
const MUTED: Color = Color::from_rgb(0.55, 0.61, 0.71);
const WHITE: Color = Color::from_rgb(0.89, 0.92, 0.97);
const AMBER: Color = Color::from_rgb(0.98, 0.74, 0.39);
#[derive(Clone, Copy)]
enum Pane {
    Settings,
    Chart,
    Clients,
}
#[derive(Debug, Clone)]
enum Message {
    Tick,
    Adapter(network::Adapter),
    Ssid(String),
    Password(String),
    Reveal,
    Generate,
    Save,
    Qr,
    Start,
    Repair,
    Stop,
    Resize(pane_grid::ResizeEvent),
    Range(usize),
    Units(bool),
    SelectPeer(String),
    Nickname(String),
    SaveNickname,
    Ping,
    Diagnostics,
    DiagnosticResult(Result<String, String>),
    Export,
    ToggleLog,
    ToggleAdvanced,
    Hide,
    Show,
    Window(Option<window::Id>, bool),
    CloseRequested(window::Id),
    Quit,
}
struct App {
    worker: network::Worker,
    tray: tray::Tray,
    config: settings::Settings,
    password: String,
    reveal: bool,
    qr: Option<qrcode::QrCode>,
    snapshot: network::Snapshot,
    traffic: traffic::Traffic,
    panels: pane_grid::State<Pane>,
    logs: VecDeque<String>,
    diagnostic: String,
    diagnosing: bool,
    peer_since: BTreeMap<String, Instant>,
    selected_peer: String,
    nickname: String,
    busy: bool,
    started: Instant,
    active_since: Option<Instant>,
    expanded_log: bool,
    quitting: Option<Instant>,
    fatal_worker: bool,
    advanced: bool,
    notice: Option<String>,
    pending_action: Option<privileges::Action>,
    has_snapshot: bool,
}
fn generated_password() -> String {
    use rand::distr::{Alphanumeric, SampleString};
    Alphanumeric.sample_string(&mut rand::rng(), 18)
}
impl App {
    fn boot() -> Self {
        let (config, password, warning) = match settings::load() {
            Ok((s, p)) => (s, p, None),
            Err(e) => (settings::Settings::default(), String::new(), Some(e)),
        };
        let panels = make_panels(config.sidebar, config.clients);
        let requested = privileges::requested(&std::env::args().collect::<Vec<_>>());
        let can_resume = warning.is_none() && !password.is_empty();
        let mut app = Self {
            worker: network::spawn(),
            tray: tray::spawn(),
            config,
            password,
            reveal: false,
            qr: None,
            snapshot: network::Snapshot::default(),
            traffic: traffic::Traffic::default(),
            panels,
            logs: VecDeque::new(),
            diagnostic: String::new(),
            diagnosing: false,
            peer_since: BTreeMap::new(),
            selected_peer: String::new(),
            nickname: String::new(),
            busy: false,
            started: Instant::now(),
            active_since: None,
            expanded_log: false,
            quitting: None,
            fatal_worker: false,
            advanced: false,
            notice: None,
            pending_action: requested.filter(|a| can_resume || *a == privileges::Action::Stop),
            has_snapshot: false,
        };
        if app.password.is_empty() {
            app.password = generated_password();
        }
        app.log(
            "BlackoutNet 0.2.3 · локальная сеть без раздачи интернета. Ожидание Windows…".into(),
        );
        app.log("Автоматическое восстановление отключено. Основное Wi-Fi-подключение защищено проверками.".into());
        if let Some(w) = warning {
            app.problem(w);
        }
        if requested.is_some() && app.pending_action.is_none() {
            app.problem("Не удалось восстановить настройки запуска. Введите имя и пароль сети и нажмите «Запустить сеть».".into());
        }
        app
    }
    fn problem(&mut self, message: String) {
        self.notice = Some(message.clone());
        self.log(message);
    }
    fn log(&mut self, message: String) {
        let message = if self.password.len() >= 8 {
            message.replace(&self.password, "[пароль скрыт]")
        } else {
            message
        };
        self.logs.push_front(format!(
            "[{}] {}",
            chrono::Local::now().format("%H:%M:%S"),
            message
        ));
        self.logs.truncate(500);
    }
    fn send(&mut self, command: network::Command) {
        if self.busy || self.quitting.is_some() {
            return;
        }
        match self.worker.tx.send(command) {
            Ok(()) => self.busy = true,
            Err(_) => {
                self.fatal_worker = true;
                self.log("Сетевой поток недоступен. Перезапустите приложение.".into());
            }
        }
    }
    fn selected(&self) -> Option<network::Adapter> {
        self.snapshot
            .adapters
            .iter()
            .find(|a| a.id == self.config.adapter)
            .cloned()
    }
    fn save(&mut self) -> bool {
        match settings::save(&self.config, &self.password) {
            Ok(()) => {
                self.log(
                    "Настройки сохранены. Пароль защищён Windows DPAPI для текущего пользователя."
                        .into(),
                );
                true
            }
            Err(e) => {
                self.problem(format!("Не удалось сохранить настройки: {e}"));
                false
            }
        }
    }
    fn network_action(&mut self, action: privileges::Action) -> Task<Message> {
        if self.busy || self.quitting.is_some() {
            return Task::none();
        }
        if action != privileges::Action::Stop {
            let validation = network::validate_credentials(&self.config.ssid, &self.password)
                .and_then(|_| network::start_guard(&self.snapshot.adapters, &self.config.adapter));
            if let Err(e) = validation {
                self.problem(e);
                return Task::none();
            }
            if !self.save() {
                return Task::none();
            }
        }
        self.notice = None;
        match privileges::is_elevated() {
            Ok(false) => match privileges::relaunch(action) {
                Ok(()) => {
                    self.quitting = Some(Instant::now());
                    self.busy = true;
                    if self.worker.tx.send(network::Command::Quit).is_err() {
                        return iced::exit();
                    }
                }
                Err(e) => self.problem(e),
            },
            Ok(true) => {
                self.send(if action == privileges::Action::Stop {
                    network::Command::Stop
                } else {
                    network::Command::Start {
                        prepare_adapter: false,
                        adapter: self.config.adapter.clone(),
                        ssid: self.config.ssid.clone(),
                        password: self.password.clone(),
                        repair: action == privileges::Action::Repair,
                    }
                });
            }
            Err(e) => self.problem(format!("Не удалось проверить права Windows: {e}")),
        }
        Task::none()
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                let mut exited = false;
                while let Ok(event) = self.worker.rx.try_recv() {
                    match event {
                        network::Event::Snapshot(s) => {
                            let now = Instant::now();
                            let mut changed = false;
                            for p in &s.peers {
                                if !self.peer_since.contains_key(&p.mac) {
                                    self.peer_since.insert(p.mac.clone(), now);
                                    changed = true;
                                    let msg = format!(
                                        "Обнаружен клиент {} · {}",
                                        p.mac,
                                        if p.authenticated {
                                            "WPA2 подтверждён"
                                        } else {
                                            "авторизация"
                                        }
                                    );
                                    self.tray.notify(msg.clone());
                                    self.log(msg);
                                }
                            }
                            let gone: Vec<_> = self
                                .peer_since
                                .keys()
                                .filter(|mac| !s.peers.iter().any(|p| &p.mac == *mac))
                                .cloned()
                                .collect();
                            for mac in gone {
                                self.peer_since.remove(&mac);
                                changed = true;
                                self.log(format!("Клиент {mac} больше не наблюдается."));
                            }
                            if let Some(id) = network::automatic_adapter(&s.adapters) {
                                self.config.adapter = id;
                            }
                            if s.state == 2 && self.snapshot.state != 2 {
                                self.active_since = Some(now);
                                self.traffic.reset();
                            }
                            if s.state != 2 {
                                self.active_since = None;
                            }
                            self.traffic.update(
                                self.started.elapsed().as_secs_f64(),
                                s.interface_id.as_deref(),
                                s.counters,
                                changed,
                            );
                            self.snapshot = s;
                            self.has_snapshot = true;
                        }
                        network::Event::Log(s) => {
                            if s.starts_with("Ошибка") || s.starts_with("Основной Wi-Fi")
                            {
                                self.tray.notify(s.clone());
                                self.notice = Some(s.clone());
                            }
                            self.log(s);
                        }
                        network::Event::Done => self.busy = false,
                        network::Event::Step(..) | network::Event::StartupFinished(_) => {},
                        network::Event::Exited => exited = true,
                    }
                }
                let actions: Vec<_> = self.tray.rx.try_iter().collect();
                for action in actions {
                    match action {
                        tray::Action::Show => return self.update(Message::Show),
                        tray::Action::Stop => {
                            return self.update(Message::Stop);
                        }
                        tray::Action::Quit => return self.update(Message::Quit),
                    }
                }
                if exited
                    || self
                        .quitting
                        .is_some_and(|t| t.elapsed() > Duration::from_secs(10))
                {
                    return iced::exit();
                }
                if self.has_snapshot
                    && let Some(action) = self.pending_action.take()
                {
                    // An elevated continuation must never launch another UAC loop.
                    if privileges::is_elevated().unwrap_or(false) {
                        return self.network_action(action);
                    }
                    self.problem("Windows не предоставила права администратора. Нажмите «Запустить сеть» повторно.".into());
                }
            }
            Message::Adapter(a) => {
                self.config.adapter = a.id;
            }
            Message::Ssid(s) => {
                self.config.ssid = s;
                self.qr = None;
            }
            Message::Password(p) => {
                self.password = p;
                self.qr = None;
            }
            Message::Reveal => self.reveal = !self.reveal,
            Message::Generate => {
                self.password = generated_password();
                self.qr = None;
            }
            Message::Save => {
                self.save();
            }
            Message::Qr => {
                if self.qr.is_some() {
                    self.qr = None;
                } else {
                    match network::validate_credentials(&self.config.ssid, &self.password) {
                        Ok(()) => {
                            self.qr = qrcode::QrCode::new(settings::qr_payload(
                                &self.config.ssid,
                                &self.password,
                            ))
                            .ok()
                        }
                        Err(e) => self.log(e),
                    }
                }
            }
            Message::Start | Message::Repair => {
                return self.network_action(if matches!(message, Message::Repair) {
                    privileges::Action::Repair
                } else {
                    privileges::Action::Start
                });
            }
            Message::Stop => return self.network_action(privileges::Action::Stop),
            Message::Range(s) => self.config.seconds = s,
            Message::Units(m) => self.config.megabytes = m,
            Message::Resize(e) => {
                let is_root =
                    matches!(self.panels.layout(),pane_grid::Node::Split{id,..} if *id==e.split);
                let ratio = if is_root {
                    e.ratio.clamp(0.18, 0.38)
                } else {
                    e.ratio.clamp(0.4, 0.8)
                };
                self.panels.resize(e.split, ratio);
                if is_root {
                    self.config.sidebar = ratio;
                } else {
                    self.config.clients = ratio;
                }
            }
            Message::SelectPeer(mac) => {
                self.nickname = self.config.nicknames.get(&mac).cloned().unwrap_or_default();
                self.selected_peer = mac;
            }
            Message::Nickname(s) => self.nickname = s.chars().take(64).collect(),
            Message::SaveNickname => {
                if !self.selected_peer.is_empty() {
                    self.config
                        .nicknames
                        .insert(self.selected_peer.clone(), self.nickname.trim().to_string());
                    self.save();
                }
            }
            Message::Ping => {
                if let Some(ip) = self
                    .snapshot
                    .peers
                    .iter()
                    .find(|p| p.mac == self.selected_peer)
                    .and_then(|p| p.ip.clone())
                {
                    self.send(network::Command::Ping(ip));
                }
            }
            Message::Diagnostics => {
                if !self.diagnosing {
                    self.diagnosing = true;
                    self.expanded_log = true;
                    self.send(network::Command::Diagnose);
                    return Task::perform(
                        async {
                            let (tx, rx) = iced::futures::channel::oneshot::channel();
                            std::thread::spawn(move || {
                                let _ = tx.send(diagnostics::collect());
                            });
                            rx.await
                                .unwrap_or_else(|_| Err("Диагностика прервана.".into()))
                        },
                        Message::DiagnosticResult,
                    );
                }
            }
            Message::DiagnosticResult(result) => {
                self.diagnosing = false;
                match result {
                    Ok(report) => {
                        self.diagnostic = report.replace(&self.password, "[пароль скрыт]");
                        self.log("Диагностика готова. «Экспорт» сохранит состояние, журнал и сведения о драйверах.".into());
                    }
                    Err(e) => self.log(e),
                }
            }
            Message::Export => {
                let result = (|| {
                    std::fs::create_dir_all(settings::directory()).map_err(|e| e.to_string())?;
                    let path = settings::directory().join(format!(
                        "BlackoutNet-report-{}.txt",
                        chrono::Local::now().format("%Y%m%d-%H%M%S")
                    ));
                    let report = format!(
                        "BlackoutNet 0.2.3\n{}\n\n{}\n\n{}",
                        serde_json::to_string_pretty(&self.snapshot).map_err(|e| e.to_string())?,
                        self.logs
                            .iter()
                            .rev()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("\n"),
                        self.diagnostic
                    );
                    std::fs::write(&path, report).map_err(|e| e.to_string())?;
                    Ok::<_, String>(path)
                })();
                match result {
                    Ok(path) => self.log(format!("Отчёт сохранён: {}", path.display())),
                    Err(e) => self.log(format!("Ошибка экспорта: {e}")),
                }
            }
            Message::ToggleLog => self.expanded_log = !self.expanded_log,
            Message::ToggleAdvanced => self.advanced = !self.advanced,
            Message::Hide | Message::Show => {
                let hide = matches!(message, Message::Hide);
                if hide && !self.tray.ready.load(Ordering::Acquire) {
                    self.log("Значок трея недоступен; окно остаётся открытым.".into());
                    return Task::none();
                }
                return window::latest().map(move |id| Message::Window(id, hide));
            }
            Message::Window(Some(id), hide) => {
                return window::set_mode(
                    id,
                    if hide {
                        window::Mode::Hidden
                    } else {
                        window::Mode::Windowed
                    },
                );
            }
            Message::Window(None, _) => {}
            Message::CloseRequested(_id) => return self.update(Message::Hide),
            Message::Quit => {
                if self.quitting.is_none() {
                    self.save();
                    self.quitting = Some(Instant::now());
                    self.busy = true;
                    if self.worker.tx.send(network::Command::Quit).is_err() {
                        return iced::exit();
                    }
                }
            }
        }
        Task::none()
    }
    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(Duration::from_millis(200)).map(|_| Message::Tick),
            window::close_requests().map(Message::CloseRequested),
        ])
    }
    fn view(&self) -> Element<'_, Message> {
        let running = self.snapshot.state == 2 && self.snapshot.error.is_none();
        let guard = network::start_guard(&self.snapshot.adapters, &self.config.adapter);
        let ready =
            !self.busy && !self.fatal_worker && guard.is_ok() && self.snapshot.error.is_none();
        let header = row![
            text("B / N").size(19).color(TEAL),
            column![
                text("BLACKOUTNET").size(20),
                text("ЛОКАЛЬНАЯ СЕТЬ  /  0.2.3").size(10).color(MUTED)
            ]
            .spacing(2),
            Space::new().width(Fill),
            container(
                text(if self.busy {
                    "Подготовка…"
                } else if running {
                    "Сеть работает"
                } else if !self.has_snapshot {
                    "Проверка адаптера…"
                } else if self.notice.is_some() {
                    "Требует внимания"
                } else if ready && self.snapshot.state == 0 {
                    "Точка доступа не готова"
                } else if ready {
                    "Готова к запуску"
                } else {
                    "Нужна настройка"
                })
                .size(12)
                .color(if running { TEAL } else { AMBER })
            )
            .padding([8, 12])
            .style(chip),
            button(if self.busy {
                "Подождите…"
            } else if running {
                "Остановить сеть"
            } else {
                "Запустить сеть"
            })
            .on_press_maybe(if self.busy {
                None
            } else if running {
                Some(Message::Stop)
            } else if ready {
                Some(Message::Start)
            } else {
                None
            })
            .padding([10, 18]),
            button("В трей")
                .on_press(Message::Hide)
                .style(secondary)
                .padding([10, 12]),
            button("Выход")
                .on_press(Message::Quit)
                .style(button::text)
                .padding([10, 8]),
        ]
        .spacing(14)
        .align_y(iced::Alignment::Center);
        let rates = self.traffic.rate;
        let factor = if self.config.megabytes { 1e-6 } else { 8e-6 };
        let unit = if self.config.megabytes {
            "МБ/с"
        } else {
            "Мбит/с"
        };
        let uptime = self
            .active_since
            .map(|t| duration(t.elapsed()))
            .unwrap_or_else(|| "—".into());
        let metrics = row![
            metric(
                "КЛИЕНТЫ",
                format!("{:02}", self.snapshot.peers.len()),
                "устройств в сети".into(),
                WHITE
            ),
            metric(
                "↓ ПРИЁМ",
                rates
                    .map(|r| format!("{:.2} {unit}", r.0 * factor))
                    .unwrap_or_else(|| "—".into()),
                format!("За сеанс: {}", traffic::bytes(self.traffic.total.0)),
                TEAL
            ),
            metric(
                "↑ ПЕРЕДАЧА",
                rates
                    .map(|r| format!("{:.2} {unit}", r.1 * factor))
                    .unwrap_or_else(|| "—".into()),
                format!("За сеанс: {}", traffic::bytes(self.traffic.total.1)),
                PURPLE
            ),
            metric(
                "ВРЕМЯ РАБОТЫ",
                uptime,
                if running {
                    "Точка доступа активна"
                } else {
                    "Нет активной точки доступа"
                }
                .into(),
                WHITE
            ),
        ]
        .spacing(10);
        let panels = pane_grid(&self.panels, |_, pane, _| {
            pane_grid::Content::new(match pane {
                Pane::Settings => self.settings_panel(),
                Pane::Chart => self.chart_panel(),
                Pane::Clients => self.clients_panel(),
            })
        })
        .spacing(8)
        .on_resize(8, Message::Resize)
        .height(Fill);
        let log_header = row![
            text("СОБЫТИЯ").size(11).color(MUTED),
            Space::new().width(Fill),
            button(if self.diagnosing {
                "Проверка…"
            } else {
                "Диагностика"
            })
            .on_press_maybe((!self.diagnosing).then_some(Message::Diagnostics))
            .style(button::text),
            button("Экспорт")
                .on_press(Message::Export)
                .style(button::text),
            button(if self.expanded_log {
                "Свернуть"
            } else {
                "Развернуть"
            })
            .on_press(Message::ToggleLog)
            .style(button::text)
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let mut events = column![].spacing(6).width(Fill);
        for message in self
            .logs
            .iter()
            .take(if self.expanded_log { 500 } else { 5 })
        {
            events = events.push(text(message).size(12).color(
                if message.contains("Ошибка") || message.contains("не удалось") {
                    AMBER
                } else {
                    MUTED
                },
            ));
        }
        if self.expanded_log && !self.diagnostic.is_empty() {
            events = events.push(text(&self.diagnostic).size(12).color(MUTED));
        }
        let log = container(column![log_header, scrollable(events).height(Fill)].spacing(4))
            .padding([8, 14])
            .style(panel);
        let body: Element<'_, Message> = if self.expanded_log {
            log.height(Fill).into()
        } else {
            column![panels, log.height(76)]
                .spacing(10)
                .height(Fill)
                .into()
        };
        let footer = row![
            text("●  Локальный режим · интернет не требуется")
                .size(11)
                .color(MUTED),
            Space::new().width(Fill),
            text(if self.quitting.is_some() {
                "Завершение…"
            } else {
                "Для устройств поблизости"
            })
            .size(11)
            .color(MUTED)
        ];
        let mut layout = column![header].spacing(10);
        if let Some(error) = self.notice.as_ref().or(self.snapshot.error.as_ref()) {
            layout = layout.push(
                container(text(error).size(13).color(AMBER))
                    .padding(10)
                    .width(Fill)
                    .style(chip),
            );
        }
        container(layout.push(metrics).push(body).push(footer))
            .padding(12)
            .height(Fill)
            .width(Fill)
            .into()
    }
    fn settings_panel(&self) -> Element<'_, Message> {
        let selected = self.selected();
        let running = self.snapshot.state == 2;
        let mut content = column![
            section("ВАША WI-FI-СЕТЬ", "Имя и пароль для подключения"),
            label("ИМЯ СЕТИ"),
            text_input("BlackoutNet", &self.config.ssid)
                .on_input_maybe((!running && !self.busy).then_some(Message::Ssid))
                .padding(10).size(14),
            label("ПАРОЛЬ"),
            text_input("Не менее 8 латинских символов", &self.password)
                .on_input_maybe((!running && !self.busy).then_some(Message::Password))
                .secure(!self.reveal).padding(10).size(14),
            row![
                button(if self.reveal { "Скрыть" } else { "Показать" }).on_press(Message::Reveal).style(button::text),
                button("Новый пароль").on_press_maybe((!running && !self.busy).then_some(Message::Generate)).style(button::text)
            ].spacing(4),
            text(if running {
                "Откройте Wi-Fi на телефоне и выберите имя работающей сети. Для изменения имени или пароля сначала остановите сеть."
            } else {
                "Нажмите «Запустить сеть» вверху и подтвердите запрос Windows. Настройки сохранятся автоматически."
            }).size(12).color(MUTED),
        ]
        .spacing(12);
        if !running
            && self.has_snapshot
            && let Err(reason) = network::start_guard(&self.snapshot.adapters, &self.config.adapter)
        {
            content = content.push(
                container(text(reason).size(12).color(AMBER))
                    .padding(10)
                    .style(chip),
            );
        }
        // Only our live session has verified the displayed password against Windows.
        if running && self.snapshot.owned && self.snapshot.ssid == self.config.ssid {
            content = content.push(
                button("Подключить телефон по QR")
                    .on_press(Message::Qr)
                    .style(secondary)
                    .width(Fill),
            );
        }
        if let Some(qr) = &self.qr {
            if running && self.snapshot.owned && self.snapshot.ssid == self.config.ssid {
                content = content.push(canvas(charts::Qr(qr)).width(Fill).height(220));
            }
        }
        content = content.push(widget::rule::horizontal(1)).push(
            button(if self.advanced {
                "Скрыть дополнительные настройки"
            } else {
                "Дополнительные настройки"
            })
            .on_press(Message::ToggleAdvanced)
            .style(button::text)
            .width(Fill),
        );
        if self.advanced {
            content = content.push(label("АДАПТЕР · АВТОМАТИЧЕСКИЙ ВЫБОР")).push(
                pick_list(
                    self.snapshot.adapters.clone(),
                    selected.clone(),
                    Message::Adapter,
                )
                .placeholder("Подключите USB Wi-Fi")
                .width(Fill)
                .text_size(12),
            );
            if let Some(a) = selected {
                content = content
                    .push(text(a.description).size(12).color(MUTED))
                    .push(text(format!("Радио: {}", a.radio)).size(11).color(MUTED));
            }
            content = content.push(button("Сохранить настройки").on_press_maybe((!self.busy).then_some(Message::Save)).style(secondary).width(Fill))
                .push(button("Восстановить точку доступа").on_press_maybe(
                    (!self.busy && !running && network::start_guard(&self.snapshot.adapters, &self.config.adapter).is_ok()).then_some(Message::Repair)
                ).style(secondary).width(Fill))
                .push(text("Используйте восстановление, если обычный запуск не помог. Оно пересоздаёт только точку доступа.").size(11).color(MUTED));
        }
        container(scrollable(content.width(Fill)).height(Fill).width(Fill))
            .padding(12)
            .height(Fill)
            .style(panel)
            .into()
    }
    fn chart_panel(&self) -> Element<'_, Message> {
        let mut ranges = row![].spacing(4);
        for (seconds, name) in [(60, "1 мин"), (300, "5 мин"), (3600, "1 час")] {
            ranges = ranges.push(
                button(name)
                    .on_press(Message::Range(seconds))
                    .style(if seconds == self.config.seconds {
                        button::primary
                    } else {
                        secondary
                    })
                    .padding([5, 9]),
            );
        }
        let top = row![
            section("ТРАФИК", "Интерфейс точки доступа"),
            Space::new().width(Fill),
            ranges
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);
        let units = row![
            text("● Приём").size(12).color(TEAL),
            text("● Передача").size(12).color(PURPLE),
            Space::new().width(Fill),
            button(if self.config.megabytes {
                "МБ/с"
            } else {
                "Мбит/с"
            })
            .on_press(Message::Units(!self.config.megabytes))
            .style(button::text)
        ]
        .spacing(16)
        .align_y(iced::Alignment::Center);
        let plot = canvas(charts::Chart {
            samples: &self.traffic.points,
            now: self.started.elapsed().as_secs_f64(),
            seconds: self.config.seconds,
            megabytes: self.config.megabytes,
        })
        .width(Fill)
        .height(Fill);
        let network = column![
            row![
                text("СЕТЬ").size(10).color(MUTED),
                Space::new().width(Fill),
                text(if self.snapshot.ssid.is_empty() {
                    "—"
                } else {
                    &self.snapshot.ssid
                })
                .size(12)
            ],
            row![
                text("АДРЕС КОМПЬЮТЕРА").size(10).color(MUTED),
                Space::new().width(Fill),
                text(self.snapshot.ip.as_deref().unwrap_or("не назначен"))
                    .size(12)
                    .color(if self.snapshot.ip.is_some() {
                        TEAL
                    } else {
                        AMBER
                    })
            ],
            text(
                if self.snapshot.state == 2
                    && self.snapshot.ip.is_some()
                    && self.snapshot.dhcp_service
                {
                    "Сеть работает. Можно подключать телефон."
                } else if self.snapshot.state == 2 {
                    "Сеть включена, но выдача адресов ещё не подтверждена."
                } else {
                    "После запуска здесь появится адрес локальной сети."
                }
            )
            .size(11)
            .color(MUTED),
        ]
        .spacing(8);
        let factor = if self.config.megabytes { 1e-6 } else { 8e-6 };
        let peak = text(format!(
            "Пик: ↓ {:.2} / ↑ {:.2} {}",
            self.traffic.peak.0 * factor,
            self.traffic.peak.1 * factor,
            if self.config.megabytes {
                "МБ/с"
            } else {
                "Мбит/с"
            }
        ))
        .size(11)
        .color(MUTED);
        container(column![top, units, plot, peak, widget::rule::horizontal(1), network].spacing(8))
            .padding(12)
            .height(Fill)
            .style(panel)
            .into()
    }
    fn clients_panel(&self) -> Element<'_, Message> {
        let mut content = column![section("КЛИЕНТЫ", "Устройства в локальной сети")].spacing(14);
        if self.snapshot.peers.is_empty() {
            content=content.push(container(column![text("Нет подключений").size(18),text("Запустите сеть и подключите к ней телефон по имени и паролю из панели слева. Устройство появится здесь автоматически.").size(12).color(MUTED)].spacing(12)).padding([20,2]));
        }
        for peer in &self.snapshot.peers {
            let name = self
                .config
                .nicknames
                .get(&peer.mac)
                .filter(|s| !s.is_empty())
                .map(|s| s.as_str())
                .unwrap_or("Устройство");
            let elapsed = self
                .peer_since
                .get(&peer.mac)
                .map(|t| duration(t.elapsed()))
                .unwrap_or_default();
            let card = column![
                row![
                    text(name).size(15),
                    Space::new().width(Fill),
                    text(elapsed).size(11).color(MUTED)
                ],
                text(&peer.mac).size(11).color(MUTED),
                text(if peer.authenticated {
                    "Пароль принят"
                } else {
                    "Подключается…"
                })
                .size(11)
                .color(if peer.authenticated { TEAL } else { AMBER }),
                text(peer.ip.as_deref().unwrap_or("IP пока не обнаружен")).size(12)
            ]
            .spacing(7);
            content = content.push(
                button(card)
                    .on_press(Message::SelectPeer(peer.mac.clone()))
                    .padding(12)
                    .width(Fill)
                    .style(secondary),
            );
        }
        if let Some(peer) = self
            .snapshot
            .peers
            .iter()
            .find(|p| p.mac == self.selected_peer)
        {
            content = content
                .push(widget::rule::horizontal(1))
                .push(label("СВОЁ НАЗВАНИЕ"))
                .push(
                    text_input("Например, мой телефон", &self.nickname)
                        .on_input(Message::Nickname)
                        .size(13)
                        .padding(8),
                )
                .push(
                    row![
                        button("Сохранить")
                            .on_press(Message::SaveNickname)
                            .style(secondary),
                        button("Проверить ping")
                            .on_press_maybe(
                                (peer.ip.is_some() && !self.busy).then_some(Message::Ping)
                            )
                            .style(secondary)
                    ]
                    .spacing(8),
                );
        }
        if self.advanced {
            content=content.push(text("Скорость и сигнал отдельных клиентов недоступны через Hosted Network. Случайный MAC телефона может изменить сохранённое название.").size(11).color(MUTED));
        }
        container(scrollable(content.width(Fill)).height(Fill).width(Fill))
            .padding(12)
            .height(Fill)
            .style(panel)
            .into()
    }
}
fn make_panels(sidebar: f32, clients: f32) -> pane_grid::State<Pane> {
    use pane_grid::{Axis, Configuration as C};
    pane_grid::State::with_configuration(C::Split {
        axis: Axis::Vertical,
        ratio: sidebar,
        a: Box::new(C::Pane(Pane::Settings)),
        b: Box::new(C::Split {
            axis: Axis::Vertical,
            ratio: clients,
            a: Box::new(C::Pane(Pane::Chart)),
            b: Box::new(C::Pane(Pane::Clients)),
        }),
    })
}
fn duration(d: Duration) -> String {
    let n = d.as_secs();
    format!("{:02}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
}
fn label(s: &str) -> Element<'_, Message> {
    text(s).size(10).color(MUTED).into()
}
fn section<'a>(title: &'a str, subtitle: &'a str) -> Element<'a, Message> {
    column![
        text(title).size(11).color(WHITE),
        text(subtitle).size(11).color(MUTED)
    ]
    .spacing(5)
    .into()
}
fn metric(title: &str, value: String, detail: String, color: Color) -> Element<'_, Message> {
    container(
        column![
            text(title).size(10).color(MUTED),
            text(value).size(27).color(color),
            text(detail).size(11).color(MUTED)
        ]
        .spacing(8),
    )
    .padding([14, 18])
    .width(Fill)
    .style(panel)
    .into()
}
fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        border: iced::Border {
            color: BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}
fn chip(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb(0.11, 0.13, 0.17).into()),
        border: iced::Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}
fn secondary(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::secondary(theme, status);
    style.background = Some(if matches!(status, button::Status::Hovered) {
        Color::from_rgb(0.19, 0.22, 0.30).into()
    } else {
        Color::from_rgb(0.12, 0.15, 0.21).into()
    });
    style.text_color = if matches!(status, button::Status::Disabled) {
        MUTED
    } else {
        WHITE
    };
    style.border.radius = 5.0.into();
    style
}
fn theme(_: &App) -> Theme {
    Theme::custom(
        "Blackout",
        iced::theme::Palette {
            background: BG,
            text: WHITE,
            primary: Color::from_rgb(0.38, 0.30, 0.72),
            success: TEAL,
            danger: Color::from_rgb(0.94, 0.39, 0.44),
            warning: AMBER,
        },
    )
}
fn main() -> iced::Result {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|s| s == "--probe-hosted-start") {
        let report = serde_json::json!({"probe":network::probe_hosted_start()}).to_string();
        if let Some(path) = args.get(2) {
            let _ = std::fs::write(path, report);
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|s| s == "--prepare-hosted") {
        let report = serde_json::json!({
            "elevated": privileges::is_elevated(),
            "preparation": network::prepare_hosted(),
            "after": network::diagnose(),
        })
        .to_string();
        if let Some(path) = args.get(2) {
            let _ = std::fs::write(path, report);
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|s| s == "--check-sharing") {
        let report = serde_json::json!({
            "elevated": privileges::is_elevated(),
            "sharing": network::full_ics_enabled(),
        })
        .to_string();
        if let Some(path) = args.get(2) {
            let _ = std::fs::write(path, report);
        } else {
            println!("{report}");
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|s| s == "--diagnose") {
        let report = match network::diagnose() {
            Ok(s) => serde_json::to_string_pretty(&s).unwrap(),
            Err(e) => serde_json::json!({"error":e}).to_string(),
        };
        if let Some(path) = args.get(2) {
            let _ = std::fs::write(path, report);
        } else {
            println!("{report}");
        }
        return Ok(());
    }
    if let Err(message) = privileges::wait_for_parent(&args) {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                message
                    .encode_utf16()
                    .chain(Some(0))
                    .collect::<Vec<_>>()
                    .as_ptr(),
                "BlackoutNet\0".encode_utf16().collect::<Vec<_>>().as_ptr(),
                0,
            );
        }
        return Ok(());
    }
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
    };
    let name: Vec<u16> = "Local\\BlackoutNet020"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if !mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                "BlackoutNet уже работает. Откройте окно через значок в трее.\0"
                    .encode_utf16()
                    .collect::<Vec<_>>()
                    .as_ptr(),
                "BlackoutNet\0".encode_utf16().collect::<Vec<_>>().as_ptr(),
                0,
            );
            CloseHandle(mutex);
        }
        return Ok(());
    }
    let result = iced::application(App::boot, App::update, App::view)
        .title("BlackoutNet — локальная Wi-Fi-сеть")
        .subscription(App::subscription)
        .theme(theme)
        .default_font(Font::with_name("Segoe UI"))
        .window(window::Settings {
            size: iced::Size::new(1200.0, 700.0),
            min_size: Some(iced::Size::new(1000.0, 640.0)),
            exit_on_close_request: false,
            ..Default::default()
        })
        .run();
    if !mutex.is_null() {
        unsafe {
            CloseHandle(mutex);
        }
    }
    result
}
