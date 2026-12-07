#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! GTA VI save editor for LARP/VIctory Xbox story saves: money shortcuts and every JSON block by hand.

mod save;

use eframe::egui;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_SAVES: &str = r"E:\Gimzzy-Larp\data\7952987A\saves";
const KEY_FILE: &str = "gta6_save_tool.py.txt";

// ---------------------------------------------------------------- translations

const LANGS: [&str; 5] = ["Français", "English", "Русский", "Українська", "中文"];

/// key -> [fr, en, ru, uk, zh]; `{0}`, `{1}`... are filled by `trf`.
const TR: &[(&str, [&str; 5])] = &[
    ("language", ["Langue", "Language", "Язык", "Мова", "语言"]),
    ("saves_dir", ["Dossier saves :", "Saves folder:", "Папка сохранений:", "Тека збережень:", "存档文件夹："]),
    ("refresh", ["Rafraîchir", "Refresh", "Обновить", "Оновити", "刷新"]),
    ("key_file", ["Fichier de clés :", "Key file:", "Файл ключей:", "Файл ключів:", "密钥文件："]),
    ("saves", ["Sauvegardes", "Saves", "Сохранения", "Збереження", "存档"]),
    ("blocks", ["Blocs", "Blocks", "Блоки", "Блоки", "数据块"]),
    ("filter", ["Filtre :", "Filter:", "Фильтр:", "Фільтр:", "筛选："]),
    ("raw", ["(brut)", "(raw)", "(как есть)", "(як є)", "（原始）"]),
    ("pick_save", ["Choisis une sauvegarde à gauche.", "Pick a save on the left.", "Выберите сохранение слева.", "Виберіть збереження ліворуч.", "请在左侧选择一个存档。"]),
    ("tab_money", ["Argent", "Money", "Деньги", "Гроші", "金钱"]),
    ("tab_block", ["Bloc JSON", "JSON block", "JSON-блок", "JSON-блок", "JSON 数据块"]),
    ("pick_block", ["Choisis un bloc à gauche.", "Pick a block on the left.", "Выберите блок слева.", "Виберіть блок ліворуч.", "请在左侧选择一个数据块。"]),
    ("exact", ["affiché indenté, réécrit compact", "shown indented, written back compact", "показан с отступами, записывается компактно", "показано з відступами, записується компактно", "缩进显示，紧凑写回"]),
    ("raw_long", ["texte brut, réécrit tel quel", "raw text, written back as is", "исходный текст, записывается как есть", "сирий текст, записується як є", "原始文本，按原样写回"]),
    ("apply_block", ["Valider le bloc", "Apply block", "Применить блок", "Застосувати блок", "应用数据块"]),
    ("cancel", ["Annuler", "Cancel", "Отмена", "Скасувати", "取消"]),
    ("save_btn", ["Enregistrer (nouvelle version + backup)", "Save (new version + backup)", "Сохранить (новая версия + резервная копия)", "Зберегти (нова версія + резервна копія)", "保存（新版本 + 备份）"]),
    ("unsaved", ["Modifications non enregistrées. Ferme le jeu avant d'enregistrer.", "Unsaved changes. Close the game before saving.", "Есть несохранённые изменения. Закройте игру перед сохранением.", "Є незбережені зміни. Закрийте гру перед збереженням.", "有未保存的更改。保存前请关闭游戏。"]),
    ("close_game", ["Ferme le jeu avant d'enregistrer.", "Close the game before saving.", "Закройте игру перед сохранением.", "Закрийте гру перед збереженням.", "保存前请关闭游戏。"]),
    ("no_money", ["Aucune ligne d'argent dans cette sauvegarde.", "No money rows in this save.", "В этом сохранении нет строк с деньгами.", "У цьому збереженні немає рядків із грошима.", "此存档中没有金钱条目。"]),
    ("col_item", ["Poste", "Item", "Статья", "Стаття", "项目"]),
    ("col_current", ["Actuel", "Current", "Сейчас", "Зараз", "当前"]),
    ("col_new", ["Nouveau", "New", "Новое", "Нове", "新值"]),
    ("col_cap", ["Plafond", "Cap", "Лимит", "Ліміт", "上限"]),
    ("max", ["Max", "Max", "Макс", "Макс", "最大"]),
    ("all_max", ["Tout au max", "All to max", "Всё на максимум", "Усе на максимум", "全部最大"]),
    ("reset", ["Remettre", "Reset", "Сбросить", "Скинути", "还原"]),
    ("apply_money", ["Appliquer l'argent", "Apply money", "Применить деньги", "Застосувати гроші", "应用金钱"]),
    ("caps_note", [
        "Plafonds = ceux du jeu, case par case. Plus de banque demande les cases supérieures débloquées par l'histoire.",
        "Caps are the game's own, box by box. More bank money needs the higher boxes the story unlocks.",
        "Лимиты — игровые, для каждой ячейки. Чтобы держать в банке больше, нужны старшие ячейки, которые открывает сюжет.",
        "Ліміти — ігрові, для кожної комірки. Щоб тримати в банку більше, потрібні старші комірки, які відкриває сюжет.",
        "上限为游戏中每个格子自身的上限。银行要存更多钱，需要剧情解锁更高级的格子。",
    ]),
    ("frozen", ["(gelé)", "(frozen)", "(заморожено)", "(заморожено)", "（冻结）"]),
    ("lucia", ["Liquide Lucia", "Lucia's cash", "Наличные Лусии", "Готівка Лусії", "露西娅现金"]),
    ("jason", ["Liquide Jason", "Jason's cash", "Наличные Джейсона", "Готівка Джейсона", "杰森现金"]),
    ("stash", ["Stash maison", "House stash", "Тайник в доме", "Схованка в будинку", "住宅藏匿处"]),
    ("bank", ["Banque (courant)", "Bank (checking)", "Банк (текущий счёт)", "Банк (поточний рахунок)", "银行（活期）"]),
    ("savings", ["Épargne familiale", "Family savings", "Семейные сбережения", "Сімейні заощадження", "家庭储蓄"]),
    ("rainy", ["Fonds de secours Jason", "Jason's rainy day fund", "Заначка Джейсона", "Заначка Джейсона", "杰森应急基金"]),
    ("found", ["{0} sauvegarde(s) d'histoire trouvée(s)", "{0} story save(s) found", "Найдено сохранений сюжета: {0}", "Знайдено збережень сюжету: {0}", "找到 {0} 个剧情存档"]),
    ("loaded", ["Chargée : {0} v{1} « {2} »", "Loaded: {0} v{1} “{2}”", "Загружено: {0} v{1} «{2}»", "Завантажено: {0} v{1} «{2}»", "已加载：{0} v{1}「{2}」"]),
    ("block_applied", ["Bloc {0} validé (pas encore enregistré)", "Block {0} applied (not saved yet)", "Блок {0} применён (ещё не сохранён)", "Блок {0} застосовано (ще не збережено)", "数据块 {0} 已应用（尚未保存）"]),
    ("nothing", ["Rien à changer", "Nothing to change", "Нечего менять", "Нічого змінювати", "没有需要更改的内容"]),
    ("money_applied", ["Argent : {0} (pas encore enregistré)", "Money: {0} (not saved yet)", "Деньги: {0} (ещё не сохранено)", "Гроші: {0} (ще не збережено)", "金钱：{0}（尚未保存）"]),
    ("saved", ["Enregistré dans {0} (ancienne version copiée dans {1})", "Saved to {0} (old version copied to {1})", "Сохранено в {0} (старая версия скопирована в {1})", "Збережено в {0} (стару версію скопійовано в {1})", "已保存到 {0}（旧版本已复制到 {1}）"]),
    ("error", ["Erreur : {0}", "Error: {0}", "Ошибка: {0}", "Помилка: {0}", "错误：{0}"]),
    ("no_save", ["aucune sauvegarde chargée", "no save loaded", "сохранение не загружено", "збереження не завантажено", "未加载存档"]),
    ("no_block", ["aucun bloc choisi", "no block selected", "блок не выбран", "блок не вибрано", "未选择数据块"]),
    ("block_shape", ["le bloc doit garder sa forme {0}", "the block must keep its shape {0}", "блок должен сохранить форму {0}", "блок має зберегти форму {0}", "数据块必须保持结构 {0}"]),
    ("not_exact", ["bloc {0} non réécrivable à l'identique, édite-le à la main", "block {0} can't be written back identically, edit it by hand", "блок {0} нельзя записать без изменений, правьте вручную", "блок {0} не можна записати без змін, редагуйте вручну", "数据块 {0} 无法原样写回，请手动编辑"]),
];

fn tr(lang: usize, key: &'static str) -> &'static str {
    TR.iter().find(|e| e.0 == key).map_or(key, |e| e.1[lang])
}

fn trf(lang: usize, key: &'static str, args: &[&str]) -> String {
    let mut s = tr(lang, key).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

/// egui's own fonts cover Latin and Cyrillic, not Chinese: add a Windows CJK font as fallback.
fn add_cjk_font(ctx: &egui::Context) {
    let dir = Path::new(r"C:\Windows\Fonts");
    let Some(bytes) = ["msyh.ttc", "simsun.ttc"].iter().find_map(|f| fs::read(dir.join(f)).ok()) else { return };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("cjk".into(), egui::FontData::from_owned(bytes).into());
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().push("cjk".into());
    }
    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------- save files

#[derive(Clone)]
struct Container {
    dir: PathBuf,
    name: String,
    version: u64,
    title: String,
}

struct Blk {
    hash: u32,
    text: String,
    /// Parse + compact re-serialisation gives the same bytes: edited as indented JSON, written back compact.
    exact: bool,
    changed: bool,
}

struct Loaded {
    c: Container,
    raw0: Vec<u8>,
    jsav: Vec<u8>,
    blocks: Vec<Blk>,
    money: Vec<save::MoneyRow>,
    money_new: Vec<i64>,
    dirty: bool,
}

impl Loaded {
    fn block(&self, h: u32) -> Option<&Blk> {
        self.blocks.iter().find(|b| b.hash == h)
    }

    fn refresh_money(&mut self) -> Result<(), String> {
        let inv = parse(&self.block(save::INV).ok_or("Inventory?")?.text)?;
        self.money = save::money_rows(save::body(&inv).ok_or("Inventory?")?)?;
        self.money_new = self.money.iter().map(|r| r.amount).collect();
        Ok(())
    }
}

fn parse(t: &str) -> Result<Value, String> {
    serde_json::from_str(t).map_err(|e| format!("JSON: {e}"))
}

fn find_containers(dir: &Path, depth: u32, out: &mut Vec<Container>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("SARC") {
            if let Some(version) = latest_version(&p) {
                let title = fs::read(p.join(format!("v{version}")).join("0")).map(|b| header_title(&b)).unwrap_or_default();
                let short = name.split('~').next().unwrap_or(&name).to_string();
                out.push(Container { dir: p, name: short, version, title });
            }
        } else if depth > 0 {
            find_containers(&p, depth - 1, out);
        }
    }
}

/// Highest committed `v<N>`: what LARP loads.
fn latest_version(dir: &Path) -> Option<u64> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let v: u64 = e.file_name().to_string_lossy().strip_prefix('v')?.parse().ok()?;
            let p = e.path();
            (p.join("0").is_file() && p.join("1").is_file() && p.join("manifest").is_file()).then_some(v)
        })
        .max()
}

fn header_title(b: &[u8]) -> String {
    if b.len() < 0x128 {
        return String::new();
    }
    let u: Vec<u16> =
        b[0x28..0x128].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&u)
}

fn load(c: Container, keys: &save::Keys) -> Result<Loaded, String> {
    let raw0 = fs::read(c.dir.join(format!("v{}", c.version)).join("0")).map_err(|e| e.to_string())?;
    let jsav = save::unpack(keys, &raw0)?;
    let blocks = save::blocks(&jsav)?
        .into_iter()
        .map(|(hash, text)| {
            let exact = serde_json::from_str::<Value>(&text).ok().and_then(|v| serde_json::to_string(&v).ok()) == Some(text.clone());
            Blk { hash, text, exact, changed: false }
        })
        .collect();
    let mut l = Loaded { c, raw0, jsav, blocks, money: vec![], money_new: vec![], dirty: false };
    l.refresh_money()?;
    Ok(l)
}

/// Backs the current version up, then commits `v<N+1>` the way LARP does (staged folder, one rename).
fn write_version(c: &Container, data: &[u8], hdr: &[u8], backups: &Path) -> Result<PathBuf, String> {
    let io = |e: std::io::Error| e.to_string();
    let cur = c.dir.join(format!("v{}", c.version));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
    let bdir = backups.join(format!("{}-v{}-{}", c.name, c.version, stamp));
    fs::create_dir_all(&bdir).map_err(io)?;
    for f in ["0", "1", "manifest"] {
        fs::copy(cur.join(f), bdir.join(f)).map_err(io)?;
    }
    let next = c.dir.join(format!("v{}", c.version + 1));
    let staged = c.dir.join(format!("v{}.new", c.version + 1));
    if next.exists() || staged.exists() {
        return Err(format!("{} ?", next.display()));
    }
    fs::create_dir(&staged).map_err(io)?;
    fs::write(staged.join("0"), data).map_err(io)?;
    fs::write(staged.join("1"), hdr).map_err(io)?;
    fs::copy(cur.join("manifest"), staged.join("manifest")).map_err(io)?;
    fs::rename(&staged, &next).map_err(io)?;
    Ok(next)
}

// ---------------------------------------------------------------- app

#[derive(PartialEq)]
enum Tab {
    Money,
    Block,
}

enum Action {
    Refresh,
    Open(usize),
    Pick(usize),
    ApplyBlock,
    ApplyMoney,
    Save,
}

struct App {
    lang: usize,
    saves: String,
    key_path: String,
    containers: Vec<Container>,
    loaded: Option<Loaded>,
    filter: String,
    pick: Option<usize>,
    edit: String,
    tab: Tab,
    status: String,
}

impl App {
    fn new() -> Self {
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
        let key_path = [exe_dir.map(|d| d.join(KEY_FILE)), Some(PathBuf::from(KEY_FILE)), Some(Path::new(env!("CARGO_MANIFEST_DIR")).join(KEY_FILE))]
            .into_iter()
            .flatten()
            .find(|p| p.is_file())
            .map_or(KEY_FILE.to_string(), |p| p.display().to_string());
        let mut app = App {
            lang: 0,
            saves: DEFAULT_SAVES.into(),
            key_path,
            containers: vec![],
            loaded: None,
            filter: String::new(),
            pick: None,
            edit: String::new(),
            tab: Tab::Money,
            status: String::new(),
        };
        let _ = app.run(Action::Refresh);
        app
    }

    fn run(&mut self, a: Action) -> Result<(), String> {
        let lang = self.lang;
        match a {
            Action::Refresh => {
                self.containers.clear();
                find_containers(Path::new(&self.saves), 5, &mut self.containers);
                self.containers.sort_by(|a, b| a.name.cmp(&b.name));
                self.status = trf(lang, "found", &[&self.containers.len().to_string()]);
            }
            Action::Open(i) => {
                let keys = save::load_keys(&self.key_path)?;
                let l = load(self.containers[i].clone(), &keys)?;
                self.status = trf(lang, "loaded", &[&l.c.name, &l.c.version.to_string(), &l.c.title]);
                self.loaded = Some(l);
                (self.pick, self.tab) = (None, Tab::Money);
                self.edit.clear();
            }
            Action::Pick(i) => {
                let b = &self.loaded.as_ref().ok_or(tr(lang, "no_save"))?.blocks[i];
                self.edit = if b.exact { save::pretty(&parse(&b.text)?) } else { b.text.clone() };
                (self.pick, self.tab) = (Some(i), Tab::Block);
            }
            Action::ApplyBlock => {
                let l = self.loaded.as_mut().ok_or(tr(lang, "no_save"))?;
                let b = &mut l.blocks[self.pick.ok_or(tr(lang, "no_block"))?];
                let v = parse(&self.edit)?;
                if save::inner_key(&v) != Some(format!("$0x{:08x}", b.hash)) {
                    return Err(trf(lang, "block_shape", &[&format!("{{\"$0x…\":{{\"$0x{:08x}\":{{…}}}}}}", b.hash)]));
                }
                let text = if b.exact { serde_json::to_string(&v).map_err(|e| e.to_string())? } else { self.edit.clone() };
                let hash = b.hash;
                if text != b.text {
                    (b.text, b.changed) = (text, true);
                    l.dirty = true;
                }
                if hash == save::INV || hash == save::STATS {
                    l.refresh_money()?;
                }
                self.status = trf(lang, "block_applied", &[&format!("{hash:08x}")]);
            }
            Action::ApplyMoney => {
                let l = self.loaded.as_mut().ok_or(tr(lang, "no_save"))?;
                let get = |h: u32| -> Result<Value, String> {
                    let b = l.block(h).ok_or(format!("{h:08x}?"))?;
                    if !b.exact {
                        return Err(trf(lang, "not_exact", &[&format!("{h:08x}")]));
                    }
                    parse(&b.text)
                };
                let (mut inv, mut st) = (get(save::INV)?, get(save::STATS)?);
                let notes = save::apply_money(
                    save::body_mut(&mut inv).ok_or("Inventory?")?,
                    save::body_mut(&mut st).ok_or("Stats?")?,
                    &l.money,
                    &l.money_new,
                )?;
                if notes.is_empty() {
                    self.status = tr(lang, "nothing").into();
                    return Ok(());
                }
                for (h, v) in [(save::INV, inv), (save::STATS, st)] {
                    let t = serde_json::to_string(&v).map_err(|e| e.to_string())?;
                    let b = l.blocks.iter_mut().find(|b| b.hash == h).unwrap();
                    if b.text != t {
                        (b.text, b.changed) = (t, true);
                    }
                }
                l.dirty = true;
                l.refresh_money()?;
                let shown = self.pick.filter(|&i| [save::INV, save::STATS].contains(&l.blocks[i].hash));
                self.status = trf(lang, "money_applied", &[&notes.join(", ")]);
                if let Some(i) = shown {
                    self.run(Action::Pick(i))?;
                    self.tab = Tab::Money;
                }
            }
            Action::Save => {
                let keys = save::load_keys(&self.key_path)?;
                let l = self.loaded.as_ref().ok_or(tr(lang, "no_save"))?;
                let repl: HashMap<u32, String> = l.blocks.iter().filter(|b| b.changed).map(|b| (b.hash, b.text.clone())).collect();
                let data = save::pack(&keys, &save::rebuild(&l.jsav, &repl)?, &l.raw0)?;
                let hdr = save::save_game_header(&data);
                let backups = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|p| p.join("backups")))
                    .unwrap_or_else(|| PathBuf::from("backups"));
                let next = write_version(&l.c, &data, &hdr, &backups)?;
                let mut c = l.c.clone();
                c.version += 1;
                self.loaded = Some(load(c, &keys)?); // re-read from disk: proves the written file decodes
                self.pick = None;
                self.run(Action::Refresh)?;
                self.status = trf(lang, "saved", &[&next.display().to_string(), &backups.display().to_string()]);
            }
        }
        Ok(())
    }
}

fn money_ui(ui: &mut egui::Ui, lang: usize, l: &mut Loaded, act: &mut Option<Action>) {
    if l.money.is_empty() {
        ui.label(tr(lang, "no_money"));
        return;
    }
    egui::Grid::new("money").striped(true).num_columns(6).show(ui, |ui| {
        for h in ["col_item", "col_current", "col_new", "col_cap"] {
            ui.strong(tr(lang, h));
        }
        ui.label("");
        ui.label("");
        ui.end_row();
        for (r, n) in l.money.iter().zip(l.money_new.iter_mut()) {
            let name = tr(lang, r.kind);
            ui.label(if r.frozen { format!("{name} {}", tr(lang, "frozen")) } else { name.to_string() });
            ui.label(format!("{} $", r.amount));
            ui.add_enabled(!r.frozen, egui::DragValue::new(n).range(0..=r.cap).speed(100.0).suffix(" $"));
            ui.label(format!("{} $", r.cap));
            if ui.add_enabled(!r.frozen, egui::Button::new(tr(lang, "max"))).clicked() {
                *n = r.cap;
            }
            if ui.add_enabled(!r.frozen, egui::Button::new("0")).clicked() {
                *n = 0;
            }
            ui.end_row();
        }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button(tr(lang, "all_max")).clicked() {
            for (r, n) in l.money.iter().zip(l.money_new.iter_mut()) {
                if !r.frozen {
                    *n = r.cap;
                }
            }
        }
        if ui.button(tr(lang, "reset")).clicked() {
            for (r, n) in l.money.iter().zip(l.money_new.iter_mut()) {
                *n = r.amount;
            }
        }
        if ui.button(tr(lang, "apply_money")).clicked() {
            *act = Some(Action::ApplyMoney);
        }
    });
    ui.add_space(8.0);
    ui.label(tr(lang, "caps_note"));
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut act = None;
        let lang = self.lang;
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr(lang, "saves_dir"));
                ui.add(egui::TextEdit::singleline(&mut self.saves).desired_width(480.0));
                if ui.button(tr(lang, "refresh")).clicked() {
                    act = Some(Action::Refresh);
                }
                ui.separator();
                ui.label(tr(lang, "language"));
                egui::ComboBox::from_id_salt("lang").selected_text(LANGS[self.lang]).show_ui(ui, |ui| {
                    for (i, name) in LANGS.iter().enumerate() {
                        ui.selectable_value(&mut self.lang, i, *name);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(tr(lang, "key_file"));
                ui.add(egui::TextEdit::singleline(&mut self.key_path).desired_width(480.0));
            });
            ui.label(&self.status);
        });
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let dirty = self.loaded.as_ref().is_some_and(|l| l.dirty);
                if ui.add_enabled(dirty, egui::Button::new(tr(lang, "save_btn"))).clicked() {
                    act = Some(Action::Save);
                }
                ui.label(tr(lang, if dirty { "unsaved" } else { "close_game" }));
            });
            // Required by Save Garage's GPL section 7 terms (NOTICE-SaveGarage): keep visible and unchanged.
            ui.horizontal(|ui| {
                ui.hyperlink_to(
                    "Based on Save Garage by NotHGM (https://github.com/NotHGM/save-garage)",
                    "https://github.com/NotHGM/save-garage",
                );
                ui.label("· not the official Save Garage, not made or supported by NotHGM");
            });
        });
        egui::SidePanel::left("left").resizable(true).default_width(340.0).show(ctx, |ui| {
            ui.heading(tr(lang, "saves"));
            for (i, c) in self.containers.iter().enumerate() {
                let sel = self.loaded.as_ref().is_some_and(|l| l.c.dir == c.dir);
                if ui.selectable_label(sel, format!("{}  v{}  {}", c.name, c.version, c.title)).clicked() {
                    act = Some(Action::Open(i));
                }
            }
            if let Some(l) = &self.loaded {
                ui.separator();
                ui.heading(tr(lang, "blocks"));
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "filter"));
                    ui.text_edit_singleline(&mut self.filter);
                });
                let f = self.filter.to_lowercase();
                egui::ScrollArea::vertical().id_salt("blocks").show(ui, |ui| {
                    for (i, b) in l.blocks.iter().enumerate() {
                        let text = format!(
                            "{}{:08x}  {}{}",
                            if b.changed { "* " } else { "" },
                            b.hash,
                            save::block_name(b.hash).unwrap_or(""),
                            if b.exact { String::new() } else { format!("  {}", tr(lang, "raw")) }
                        );
                        if (f.is_empty() || text.to_lowercase().contains(&f))
                            && ui.selectable_label(self.pick == Some(i), text).clicked()
                        {
                            act = Some(Action::Pick(i));
                        }
                    }
                });
            }
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            let Some(l) = &mut self.loaded else {
                ui.label(tr(lang, "pick_save"));
                return;
            };
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Money, tr(lang, "tab_money"));
                ui.selectable_value(&mut self.tab, Tab::Block, tr(lang, "tab_block"));
            });
            ui.separator();
            match (&self.tab, self.pick) {
                (Tab::Money, _) => money_ui(ui, lang, l, &mut act),
                (Tab::Block, None) => {
                    ui.label(tr(lang, "pick_block"));
                }
                (Tab::Block, Some(i)) => {
                    let b = &l.blocks[i];
                    ui.label(format!(
                        "{:08x}  {}  —  {}",
                        b.hash,
                        save::block_name(b.hash).unwrap_or("?"),
                        tr(lang, if b.exact { "exact" } else { "raw_long" })
                    ));
                    ui.horizontal(|ui| {
                        if ui.button(tr(lang, "apply_block")).clicked() {
                            act = Some(Action::ApplyBlock);
                        }
                        if ui.button(tr(lang, "cancel")).clicked() {
                            act = Some(Action::Pick(i));
                        }
                    });
                    egui::ScrollArea::both().id_salt("edit").show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut self.edit).code_editor().desired_width(f32::INFINITY).desired_rows(40));
                    });
                }
            }
        });
        if let Some(a) = act {
            if let Err(e) = self.run(a) {
                self.status = trf(self.lang, "error", &[&e]);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "GTA VI save editor (LARP)",
        opts,
        Box::new(|cc| {
            add_cjk_font(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
}
