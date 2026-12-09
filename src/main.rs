use ratatui::{
    backend::CrosstermBackend,
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame, Terminal,
};
use std::io;
use std::time::{Duration, Instant};

// ================= 伪随机 =================
struct Rng(u64);
impl Rng {
    fn new() -> Self {
        Rng(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64
                | 1,
        )
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            lo
        } else {
            lo + (self.next() as usize) % (hi - lo)
        }
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.range(0, xs.len())]
    }
}

// ================= 数据 =================
const DANMAKU: &[&str] = &[
    "康神开播了？真的假的", "kskbl", "吓哭了", "康神牛逼", "世一狙！", "酱味大鸡",
    "以下犯上⚡", "兰花草启动", "降维打击", "没胖我真的瘦了", "流水的天才铁打的ZmjjKK",
    "天不生我康神 VCT万古如长夜", "KK的手势舞", "战斗脸警告", "对也够的拙劣模仿罢了",
    "康康我啊，最喜欢打狙了", "LET'S GO", "Nice！", "我太狂了", "带兰花来了",
];

struct Quote(&'static str, &'static str);
const QUOTES: &[Quote] = &[
    Quote("我从山中来，带着兰花草。家中无富贵，口袋无财宝。", "兰花草小曲"),
    Quote("都是同龄人，我原本没想降维打击。", "酱味大鸡·降维打击"),
    Quote("没胖，woc 我真比以前瘦了，你再这样说我胖了，我真的受不了嘞~", "没胖我真的瘦了"),
    Quote("输你一场，不代表我们会一直输给你。", "赛场豪言"),
    Quote("天不生我们 EDG，VCT CN 万古如长夜。", "羁绊之名"),
    Quote("不要小瞧 EDG 所有人的羁绊啊。", "羁绊之名"),
    Quote("流水的天才，铁打的 ZmjjKK。", "粉丝赞梗"),
    Quote("我是冠军，他算什么东西？", "冠军自信"),
    Quote("狙击枪我起了，对面就要输。", "世一狙"),
    Quote("我太狂了！", "口头禅"),
    Quote("面善打个 D 啊，喜欢我的战斗脸吗？", "直播互动"),
    Quote("你们再这样串，我真的要受不了勒。", "反串警告"),
];

const GAME_WORDS: &[&str] = &["kskbl", "zdjd", "吓哭了", "以下犯上", "酱味大鸡", "兰花草"];

const DM_COLORS: [Color; 6] = [
    Color::Red, Color::Green, Color::Yellow,
    Color::Blue, Color::Magenta, Color::Cyan,
];

const TITLE_LINES: &[&str] = &[
    " _  __ ____   _  __ ____   _     ",
    "| |/ // ___| | |/ /| __| ) | |    ",
    "| ' / \\___ \\ | ' / | __ <  | |    ",
    "| . \\  ___) || . \\ | |_| \\ | |___ ",
    "|_|\\_\\|____/ |_|\\_\\|___|_/ |_____|",
];

// ================= 状态机 =================
#[derive(PartialEq, Clone, Copy)]
enum Mode { Menu, Danmaku, Quote, Typing, Sniper, Gesture }

struct Danmaku { text: Vec<char>, pos: usize, color: usize, lane: usize }

struct App {
    mode: Mode,
    rng: Rng,
    quit: bool,
    status_msg: String,
    danmakus: Vec<Danmaku>,
    heat: u64,
    online: usize,
    current_quote: Option<(String, String)>,
    history: Vec<usize>,
    word: String,
    buf: String,
    score: i32,
    misses: i32,
    typing_deadline: Instant,
    game_msg: String,
    game_over: bool,
    round: usize,
    hits: usize,
    target_col: usize,
    sniper_deadline: Instant,
    sniper_msg: String,
    gesture_t: f32,
    gesture_zeus: bool,
}

impl App {
    fn new(mode: Mode) -> Self {
        App {
            mode, rng: Rng::new(), quit: false, status_msg: String::new(),
            danmakus: Vec::new(), heat: 100_000, online: 5000,
            current_quote: None, history: Vec::new(),
            word: String::new(), buf: String::new(), score: 0, misses: 0,
            typing_deadline: Instant::now(), game_msg: String::new(), game_over: false,
            round: 1, hits: 0, target_col: 10,
            sniper_deadline: Instant::now(), sniper_msg: String::new(),
            gesture_t: 0.0, gesture_zeus: false,
        }
    }

    fn enter(&mut self, mode: Mode) {
        self.mode = mode;
        match mode {
            Mode::Danmaku => { self.danmakus.clear(); self.heat = 100_000; }
            Mode::Quote => { self.current_quote = None; self.history.clear(); }
            Mode::Typing => self.start_typing_round(),
            Mode::Sniper => {
                self.round = 1; self.hits = 0;
                self.sniper_msg = "准备狙击！".into();
                self.next_sniper_target();
            }
            Mode::Gesture => self.gesture_t = 0.0,
            Mode::Menu => {}
        }
    }

    fn start_typing_round(&mut self) {
        self.buf.clear();
        self.word = self.rng.pick(GAME_WORDS).to_string();
        self.typing_deadline = Instant::now() + Duration::from_secs(5);
        self.game_over = false;
        self.game_msg = "拦截它！".into();
    }

    fn next_sniper_target(&mut self) {
        let limit = (1.5 - (self.round as f32) * 0.08).max(0.6);
        self.target_col = self.rng.range(2, 40);
        self.sniper_deadline = Instant::now() + Duration::from_secs_f32(limit);
    }

    fn tick(&mut self) {
        match self.mode {
            Mode::Danmaku => self.tick_danmaku(),
            Mode::Typing => {
                if !self.game_over && Instant::now() >= self.typing_deadline {
                    self.misses += 1;
                    self.game_msg = "手速太慢，弹幕溜了~".into();
                    self.after_typing_result();
                }
            }
            Mode::Sniper => {
                if Instant::now() >= self.sniper_deadline {
                    self.sniper_msg = "💨 空枪！面善打个 D 啊".into();
                    self.next_round_sniper(false);
                }
            }
            Mode::Gesture => self.gesture_t += 0.08,
            _ => {}
        }
    }

    fn tick_danmaku(&mut self) {
        for d in self.danmakus.iter_mut() { d.pos += 2; }
        if self.rng.next() % 100 < 60 {
            let used: Vec<usize> = self.danmakus.iter().map(|d| d.lane).collect();
            let free: Vec<usize> = (0..16).filter(|l| !used.contains(l)).collect();
            if !free.is_empty() {
                // 避免和屏幕上已有弹幕内容重复
                let active: Vec<String> = self.danmakus.iter()
                    .map(|d| d.text.iter().collect())
                    .collect();
                let candidates: Vec<&str> = DANMAKU.iter()
                    .filter(|t| !active.contains(&(*t).to_string()))
                    .copied()
                    .collect();
                let pool: &str = if candidates.is_empty() {
                    self.rng.pick(DANMAKU)
                } else {
                    self.rng.pick(&candidates)
                };
                let lane = free[self.rng.range(0, free.len())];
                self.danmakus.push(Danmaku {
                    text: pool.chars().collect(),
                    pos: 0,
                    color: self.rng.range(0, DM_COLORS.len()),
                    lane,
                });
            }
        }
        self.heat += self.rng.range(1, 500) as u64;
        self.online = 1000 + self.rng.range(0, 9000);
    }

    fn after_typing_result(&mut self) {
        if self.score >= 10 {
            self.game_msg = "训练完成！你就是合格的串子（bushi）——世一梗！".into();
            self.game_over = true;
        } else if self.misses >= 5 {
            self.game_msg = "漏了弹幕，CXY：你们再这样串，我真的要受不了勒。".into();
            self.game_over = true;
        } else {
            self.start_typing_round();
        }
    }

    fn next_round_sniper(&mut self, hit: bool) {
        if hit { self.hits += 1; }
        if self.round >= 10 {
            self.status_msg = match self.hits {
                10 => "最终战绩 10/10 —— 五图111杀纪录黯然失色。我是冠军！".into(),
                h if h >= 7 => format!("最终战绩 {h}/10 —— 狙击枪我起了，对面真输了。"),
                h => format!("最终战绩 {h}/10 —— 建议回训练营练练。吓哭了。"),
            };
            self.mode = Mode::Menu;
            return;
        }
        self.round += 1;
        self.next_sniper_target();
    }

    fn on_key(&mut self, code: KeyCode) {
        if self.mode == Mode::Menu {
            match code {
                KeyCode::Char(c) if c.is_ascii_digit() => match c {
                    '1' => self.enter(Mode::Danmaku),
                    '2' => self.enter(Mode::Quote),
                    '3' => self.enter(Mode::Typing),
                    '4' => self.enter(Mode::Sniper),
                    '5' => {
                        let m = match self.rng.range(0, 4) {
                            0 => Mode::Danmaku, 1 => Mode::Quote,
                            2 => Mode::Typing, _ => Mode::Sniper,
                        };
                        self.status_msg = "随机大活：启动！".into();
                        self.enter(m);
                    }
                    '6' => self.enter(Mode::Gesture),
                    '0' => self.quit = true,
                    _ => self.status_msg = "指令不存在~ 弹幕：真的假的？".into(),
                },
                KeyCode::Char('q') | KeyCode::Char('Q') => self.quit = true,
                _ => {}
            }
            return;
        }
        let back = matches!(code, KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc);
        match self.mode {
            Mode::Danmaku => {
                if back {
                    self.status_msg = "弹幕雨结束~ CXY：你们再这样串，我真的要受不了勒。".into();
                    self.mode = Mode::Menu;
                }
            }
            Mode::Quote => {
                if back { self.mode = Mode::Menu; }
                if code == KeyCode::Enter { self.draw_quote(); }
            }
            Mode::Typing => {
                if self.game_over {
                    if matches!(code, KeyCode::Enter) || back { self.mode = Mode::Menu; }
                    return;
                }
                if back {
                    if code == KeyCode::Char('q') || code == KeyCode::Char('Q') {
                        self.status_msg = format!("训练结束，得分 {}", self.score);
                    }
                    self.mode = Mode::Menu;
                    return;
                }
                match code {
                    KeyCode::Backspace => { self.buf.pop(); }
                    KeyCode::Char(c) => {
                        self.buf.push(c);
                        if self.word.starts_with(&self.buf) {
                            if self.buf == self.word {
                                self.score += 1;
                                self.game_msg = format!("拦截成功 +1（得分 {}/10）", self.score);
                                self.after_typing_result();
                            }
                        } else {
                            self.misses += 1;
                            self.game_msg = "串子把弹幕带走了！(输入错误)".into();
                            self.after_typing_result();
                        }
                    }
                    _ => {}
                }
            }
            Mode::Sniper => {
                if back {
                    self.status_msg = format!("退出对局，命中 {}/10", self.hits);
                    self.mode = Mode::Menu;
                    return;
                }
                if code == KeyCode::Enter {
                    let taunts = ["一枪一个！", "世一狙！", "对面就要输！", "Nice！", "LET'S GO！"];
                    self.sniper_msg = format!("💥 {}", self.rng.pick(&taunts));
                    self.next_round_sniper(true);
                }
            }
            Mode::Gesture => {
                if back { self.mode = Mode::Menu; }
                if code == KeyCode::Char(' ') {
                    self.gesture_zeus = !self.gesture_zeus;
                }
            }
            Mode::Menu => {}
        }
    }

    fn draw_quote(&mut self) {
        let mut idx = self.rng.range(0, QUOTES.len());
        for _ in 0..30 {
            if !self.history.contains(&idx) { break; }
            idx = self.rng.range(0, QUOTES.len());
        }
        self.history.push(idx);
        let Quote(q, tag) = QUOTES[idx];
        self.current_quote = Some((q.to_string(), tag.to_string()));
        if self.history.len() >= QUOTES.len() {
            self.status_msg = "集齐全部语录！流水的天才，铁打的 ZmjjKK！".into();
            self.history.clear();
        }
    }
}
// ================= 渲染 =================
fn draw(f: &mut Frame, app: &mut App) {
    match app.mode {
        Mode::Menu => draw_menu(f, app),
        Mode::Danmaku => draw_danmaku(f, app),
        Mode::Quote => draw_quote(f, app),
        Mode::Typing => draw_typing(f, app),
        Mode::Sniper => draw_sniper(f, app),
        Mode::Gesture => draw_gesture(f, app),
    }
}

fn draw_menu(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Clear, area);
    let chunks = ratatui::layout::Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            ratatui::layout::Constraint::Length(TITLE_LINES.len() as u16 + 3),
            ratatui::layout::Constraint::Min(8),
            ratatui::layout::Constraint::Length(3),
        ])
        .split(area);

    let mut title: Vec<Line> = Vec::new();
    for (i, line) in TITLE_LINES.iter().enumerate() {
        let color = if i % 2 == 0 { Color::Magenta } else { Color::LightMagenta };
        title.push(Line::from(Span::styled(
            *line,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )));
    }
    title.push(Line::from(Span::styled(
        "        —— 康神开播了 ——  TUI v3.0",
        Style::default().fg(Color::Cyan),
    )));
    title.push(Line::from(Span::styled(
        "     理性玩梗 · 拒绝串子 · kskblzdjd",
        Style::default().fg(Color::DarkGray),
    )));
    f.render_widget(Paragraph::new(title).alignment(Alignment::Center), chunks[0]);

    let menu_item = |n: &str, t: &str| Line::from(vec![
        Span::styled(format!("  {n} "), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
        Span::raw(format!("· {t}")),
    ]);
    let menu_text = vec![
        menu_item("1", "康神开播了（弹幕雨）"),
        menu_item("2", "康神语录轮盘"),
        menu_item("3", "串康训练（打字游戏）"),
        menu_item("4", "世一狙（反应小游戏）"),
        menu_item("5", "随机启动一个大活"),
        menu_item("6", "以下犯上手势（3D 动画）"),
        menu_item("0", "退出（下次再见）"),
        Line::from(""),
        Line::from(Span::styled("        /\\_/\\    ( o.o )  ← 世一狙·康神", Style::default().fg(Color::Green))),
        Line::from(Span::styled("         > ^ <   [狂徒] 已就位", Style::default().fg(Color::Green))),
    ];
    f.render_widget(
        Paragraph::new(menu_text)
            .block(Block::default().borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(" 请选择节目 "))
            .alignment(Alignment::Center),
        chunks[1],
    );

    let status = if app.status_msg.is_empty() {
        "康神：输你一场，不代表我们会一直输给你。".to_string()
    } else { app.status_msg.clone() };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" kskbl > ", Style::default().fg(Color::Cyan)),
            Span::raw(status),
        ]))
        .block(Block::default().borders(Borders::TOP).border_style(Style::default().fg(Color::DarkGray))),
        chunks[2],
    );
}

fn draw_danmaku(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Clear, area);
    let chunks = ratatui::layout::Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            ratatui::layout::Constraint::Length(3),
            ratatui::layout::Constraint::Min(6),
            ratatui::layout::Constraint::Length(1),
        ])
        .split(area);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 【康神开播了】", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" CXY 直播间弹幕雨模拟  "),
            Span::styled("q/Esc 返回菜单", Style::default().fg(Color::DarkGray)),
        ]))
        .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow))),
        chunks[0],
    );

    let dm = chunks[1];
    let lanes = dm.height as usize;
    let width = dm.width as usize;
    app.danmakus.retain(|d| d.lane < lanes);
    for d in &app.danmakus {
        let tw = d.text.len();
        let start = width as i64 - d.pos as i64 - tw as i64;
        if start + tw as i64 <= 0 { continue; }
        let skip = (-start).max(0) as usize;
        let take = ((width as i64).saturating_sub(start.max(0))) as usize;
        let vis: String = d.text.iter().skip(skip).take(take).collect();
        let pad = start.max(0) as usize;
        let style = Style::default().fg(DM_COLORS[d.color % DM_COLORS.len()]);
        let _ = f.buffer_mut().set_stringn(
            dm.x + pad as u16, dm.y + d.lane as u16, &vis, width, style);
    }
    app.danmakus.retain(|d| d.pos < width);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 直播间热度: ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("{}", app.heat), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::styled(format!("   在线: {}   当前人数还在涨！", app.online), Style::default().fg(Color::DarkGray)),
        ])),
        chunks[2],
    );
}

fn draw_quote(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Clear, area);
    let chunks = ratatui::layout::Layout::default()
        .direction(Direction::Vertical)
        .constraints([ratatui::layout::Constraint::Min(6), ratatui::layout::Constraint::Length(3)])
        .split(area);

    let mut lines = vec![Line::from(Span::styled("【康神语录轮盘】",
        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))];
    match &app.current_quote {
        Some((q, tag)) => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(format!("「{q}」"),
                Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD))));
            lines.push(Line::from(Span::styled(format!("—— {tag}"), Style::default().fg(Color::DarkGray))));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!("已收集 {}/{} 条", app.history.len(), QUOTES.len()),
                Style::default().fg(Color::Cyan))));
        }
        None => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled("按 回车 抽取康神语录", Style::default().fg(Color::Cyan))));
        }
    }
    f.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center).wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Magenta)).title(" 语录轮盘 ")),
        chunks[0],
    );
    let status = if app.status_msg.is_empty() {
        "回车抽取 / q 返回".to_string()
    } else { app.status_msg.clone() };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" >>> ", Style::default().fg(Color::Cyan)),
            Span::raw(status),
        ])),
        chunks[1],
    );
}

fn countdown_bar(remain: f32, total: f32) -> String {
    let bar_len = 30usize;
    let filled = ((remain / total.max(0.001)) * bar_len as f32).clamp(0.0, bar_len as f32) as usize;
    "█".repeat(filled) + &"░".repeat(bar_len - filled)
}

fn draw_typing(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Clear, area);
    let chunks = ratatui::layout::Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            ratatui::layout::Constraint::Length(3),
            ratatui::layout::Constraint::Min(6),
            ratatui::layout::Constraint::Length(3),
        ])
        .split(area);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 【串康训练】", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" 快速输入屏幕上的暗号！  "),
            Span::styled("q/Esc 退出", Style::default().fg(Color::DarkGray)),
        ]))
        .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow))),
        chunks[0],
    );

    let mut lines = vec![Line::from("")];
    if app.game_over {
        lines.push(Line::from(Span::styled(&app.game_msg,
            Style::default().fg(if app.score >= 10 { Color::Green } else { Color::Red })
                .add_modifier(Modifier::BOLD))));
        lines.push(Line::from(Span::styled("按回车/q 返回菜单", Style::default().fg(Color::DarkGray))));
    } else {
        lines.push(Line::from(vec![
            Span::styled(" 拦截弹幕: ", Style::default().fg(Color::Cyan)),
            Span::styled(&app.word, Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD)),
        ]));
        let remain = app.typing_deadline.saturating_duration_since(Instant::now()).as_secs_f32();
        let bar = countdown_bar(remain, 5.0);
        lines.push(Line::from(Span::styled(format!(" {bar} {remain:.1}s"),
            Style::default().fg(if remain > 2.0 { Color::Green } else { Color::Red }))));
        lines.push(Line::from(vec![
            Span::styled(" > ", Style::default().fg(Color::Cyan)),
            Span::styled(&app.buf, Style::default().fg(Color::White)),
        ]));
        lines.push(Line::from(Span::styled(&app.game_msg, Style::default().fg(Color::DarkGray))));
    }
    f.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan)).title(" 打字区 ")),
        chunks[1],
    );
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 得分: ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("{}/10", app.score), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::styled("   漏球: ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("{}/5", app.misses), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
        ]))
        .block(Block::default().borders(Borders::TOP).border_style(Style::default().fg(Color::DarkGray))),
        chunks[2],
    );
}

fn draw_sniper(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Clear, area);
    let chunks = ratatui::layout::Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            ratatui::layout::Constraint::Length(3),
            ratatui::layout::Constraint::Min(6),
            ratatui::layout::Constraint::Length(3),
        ])
        .split(area);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 【世一狙】", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" 敌人出现时敲回车狙击！  "),
            Span::styled("q/Esc 退出", Style::default().fg(Color::DarkGray)),
        ]))
        .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow))),
        chunks[0],
    );

    let field = chunks[1];
    let fw = field.width as usize;
    let mid_y = field.y + field.height / 2;
    let pos = app.target_col.min(fw.saturating_sub(4));
    let _ = f.buffer_mut().set_string(
        field.x + pos as u16, mid_y, "◎敌", Style::default().fg(Color::Red));
    let line = "-".repeat(fw.saturating_sub(2));
    let _ = f.buffer_mut().set_string(
        field.x + 1, field.y + 1, &line, Style::default().fg(Color::DarkGray));

    let remain = app.sniper_deadline.saturating_duration_since(Instant::now()).as_secs_f32();
    let limit = (1.5 - (app.round as f32) * 0.08).max(0.6);
    let bar = countdown_bar(remain, limit);

    f.render_widget(
        Paragraph::new(vec![
            Line::from(""),
            Line::from(vec![
                Span::styled(format!(" 第 {}/10 杀 ", app.round),
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::styled(&app.sniper_msg, Style::default().fg(Color::Green)),
            ]),
            Line::from(Span::styled(format!(" {bar} {remain:.1}s"),
                Style::default().fg(if remain > limit * 0.5 { Color::Green } else { Color::Red }))),
        ])
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)).title(" 靶场 ")),
        chunks[1],
    );
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 命中: ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("{}/10", app.hits), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::styled("   （狙击枪我起了，对面就要输）", Style::default().fg(Color::DarkGray)),
        ]))
        .block(Block::default().borders(Borders::TOP).border_style(Style::default().fg(Color::DarkGray))),
        chunks[2],
    );
}

// ================= 3D 手势动画（以下犯上） =================
type Seg = ([f32; 3], [f32; 3]);

/// 一只手的线框模型（手指朝上，掌心朝观众，y 轴向上）
fn hand_segments() -> Vec<Seg> {
    let mut v: Vec<Seg> = Vec::new();
    let xs = [-2.5f32, 2.5];
    let ys = [-4.0, -0.5];
    let zs = [-0.8, 0.8];
    let c = |i: usize, j: usize, k: usize| [xs[i], ys[j], zs[k]];
    // 手掌盒 12 条棱
    v.push((c(0,0,0), c(1,0,0))); v.push((c(1,0,0), c(1,1,0))); v.push((c(1,1,0), c(0,1,0))); v.push((c(0,1,0), c(0,0,0)));
    v.push((c(0,0,1), c(1,0,1))); v.push((c(1,0,1), c(1,1,1))); v.push((c(1,1,1), c(0,1,1))); v.push((c(0,1,1), c(0,0,1)));
    v.push((c(0,0,0), c(0,0,1))); v.push((c(1,0,0), c(1,0,1))); v.push((c(0,1,0), c(0,1,1))); v.push((c(1,1,0), c(1,1,1)));
    // 四指
    let fx = [-1.9f32, -0.65, 0.65, 1.9];
    let fy = [2.2f32, 3.4, 2.9, 1.8];
    for i in 0..4 {
        for &z in &[-0.5f32, 0.5] {
            v.push(([fx[i], -0.5, z], [fx[i], fy[i], z]));
        }
        v.push(([fx[i], fy[i], -0.5], [fx[i], fy[i], 0.5]));
    }
    // 拇指
    for &z in &[-0.4f32, 0.4] {
        v.push(([-2.5, -3.0, z], [-4.5, -1.2, z]));
    }
    v
}

fn draw_gesture(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Clear, area);
    let chunks = ratatui::layout::Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            ratatui::layout::Constraint::Length(3),
            ratatui::layout::Constraint::Min(10),
            ratatui::layout::Constraint::Length(3),
        ])
        .split(area);

    let ver = if app.gesture_zeus { "宙神版 · 闪电手势" } else { "康神版" };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 【以下犯上手势】", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(format!(" 3D 动画 · {}  ", ver)),
            Span::styled("空格切换版本 · q/Esc 返回", Style::default().fg(Color::DarkGray)),
        ]))
        .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow))),
        chunks[0],
    );

    let dm = chunks[1];
    let cx = dm.x as f32 + dm.width as f32 / 2.0;
    let cy = dm.y as f32 + dm.height as f32 / 2.0;
    let t = app.gesture_t;
    let yaw = t * 1.1;
    let beat = (t * 2.6).sin();
    let gap = 6.5 + beat * 1.0;
    // 根据窗口高度自适应缩放，保证两只手都能完整显示且分开
    let half = (dm.height as f32 / 2.0 - 0.5).max(2.0);
    let y_scale = (half / (gap + 3.0)).clamp(0.55, 1.5);
    let x_scale = y_scale * 2.3;
    const MS: f32 = 0.85; // 模型缩放
    let segs = hand_segments();
    let (cos_y, sin_y) = (yaw.cos(), yaw.sin());
    let (cos_t, sin_t) = (0.35f32.cos(), 0.35f32.sin());

    for hand in 0..2i32 {
        // hand 0 = 上手（康神版：手指朝下），hand 1 = 下手
        let dir: f32 = if hand == 0 { -1.0 } else { 1.0 };
        let z_tilt = if app.gesture_zeus { dir * 0.45 } else { 0.0 };
        let (cz, sz) = (z_tilt.cos(), z_tilt.sin());
        let y_off = if hand == 0 { gap } else { -gap };
        for (a, b) in &segs {
            let steps = 26usize;
            for s in 0..=steps {
                let k = s as f32 / steps as f32;
                let p = [
                    (a[0] + (b[0] - a[0]) * k) * MS,
                    (a[1] + (b[1] - a[1]) * k) * MS,
                    (a[2] + (b[2] - a[2]) * k) * MS,
                ];
                // 上手翻转（手指朝下）
                let y = p[1] * dir;
                // 宙神版 z 轴倾斜（闪电手势）
                let (x1, y1) = (p[0] * cz - y * sz, p[0] * sz + y * cz);
                // x 轴固定倾斜，增强立体感
                let y2 = y1 * cos_t - p[2] * sin_t;
                let z2 = y1 * sin_t + p[2] * cos_t;
                // 上下平移
                let y3 = y2 + y_off;
                // 绕 Y 轴旋转
                let x3 = x1 * cos_y + z2 * sin_y;
                let z3 = -x1 * sin_y + z2 * cos_y;
                // 透视投影（字符列高比 ≈ 2:1）
                let sc = 14.0 / (14.0 - z3);
                let col = (cx + x3 * sc * x_scale).round() as i32;
                let row = (cy - y3 * sc * y_scale).round() as i32;
                if col < dm.x as i32 || col >= (dm.x + dm.width) as i32
                    || row < dm.y as i32 || row >= (dm.y + dm.height) as i32 {
                    continue;
                }
                let (ch, style): (&str, Style) = if z3 > 0.8 {
                    ("*", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                } else if z3 > -0.3 {
                    ("+", Style::default().fg(Color::Cyan))
                } else {
                    ("·", Style::default().fg(Color::DarkGray))
                };
                let mut cell = ratatui::buffer::Cell::new(ch);
                cell.set_style(style);
                f.buffer_mut()[(col as u16, row as u16)] = cell;
            }
        }
    }

    // 闪电脉冲：双手合拢到位时中间闪光
    if beat > 0.7 {
        let mut flash = ratatui::buffer::Cell::new("⚡");
        flash.set_style(Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD));
        let bx = f.buffer_mut();
        for dx in [-3i32, 0, 3] {
            let col = cx as i32 + dx;
            if col >= dm.x as i32 && col < (dm.x + dm.width) as i32 {
                bx[(col as u16, cy as u16)] = flash.clone();
            }
        }
    }

    let tip = if app.gesture_zeus {
        "宙神版：闪电形手势（London Masters 日本解说教学同款）· 空格换回康神版"
    } else {
        "康神版：左手在上·手心向下 / 右手在下·手心向上 —— 以下犯上 ⚡ 伦敦大师赛名场面"
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(tip, Style::default().fg(Color::Cyan)))
            .alignment(Alignment::Center))
        .block(Block::default().borders(Borders::TOP).border_style(Style::default().fg(Color::DarkGray))),
        chunks[2],
    );
}

// ================= 主循环 =================
fn run(mode: Mode) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let mut app = App::new(mode);
    app.enter(mode); // 子命令直达模式时也要初始化游戏状态
    let tick_rate = Duration::from_millis(80);
    let mut last_tick = Instant::now();
    let result = loop {
        if let Err(e) = terminal.draw(|f| draw(f, &mut app)) { break Err(e); }
        if app.quit { break Ok(()); }
        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or(Duration::ZERO);
        if event::poll(timeout).unwrap_or(false) {
            if let Ok(Event::Key(k)) = event::read() {
                if k.kind == KeyEventKind::Press {
                    app.on_key(k.code);
                }
            }
        }
        if last_tick.elapsed() >= tick_rate {
            app.tick();
            last_tick = Instant::now();
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    result
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.first().map(|s| s.as_str()) {
        Some("danmaku") => Mode::Danmaku,
        Some("quote") => Mode::Quote,
        Some("typing") => Mode::Typing,
        Some("sniper") => Mode::Sniper,
        Some("gesture") => Mode::Gesture,
        Some("random") => Mode::Danmaku, // 菜单里随机
        Some("-h") | Some("--help") => {
            println!("用法: kskbl [danmaku|quote|typing|sniper|gesture|random]");
            return;
        }
        _ => Mode::Menu,
    };
    if let Err(e) = run(mode) {
        eprintln!("出错了: {e}");
        std::process::exit(1);
    }
}
