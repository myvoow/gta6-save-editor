//! GTA VI Xbox story save (ASAV v2 as LARP/VIctory store it) <-> JSAV, and the money model.
//! Format: Save Garage engine/xboxsave.py (ASAV part from Noamb15/gta6-ps5-to-victory, MIT).
//! Money: gta6-save-cli internal/gta6/{schema,money,inspect}.go, rows classified by their parent box.
//! Keys: read as text from alfizari/GTA-6-Save-decrypt gta6_save_tool.py @ea3b8f4, checked by fingerprint.

use aes::Aes256;
use ctr::cipher::{KeyIvInit, StreamCipher};
use serde_json::Value;
use sha2::digest::generic_array::GenericArray;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

const HDR: usize = 0x170;
const TAG: usize = 32;
const SEED: u32 = 0x4BF6_72ED;
const FINGERPRINT: &str = "b988fa760a79070220eefecbf274a5fc549f49d4d983a1d54cb6ac878ec09ebb";
pub const INV: u32 = 0xd3f5_9a5e;
pub const STATS: u32 = 0x0635_cbd9;

pub struct Keys {
    key: [u8; 32],
    ctr: [u8; 16],
    inner: [u32; 8],
    outer: [u32; 8],
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

fn put_u32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

// ---------------------------------------------------------------- key file (read as text, never run)

/// Text right after `NAME` on the line that assigns it (`NAME = ...`).
fn assignment<'a>(text: &'a str, name: &str) -> Result<&'a str, String> {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix(name) {
            if rest.trim_start().starts_with('=') {
                return Ok(&text[at + line.len() - t.len() + name.len()..]);
            }
        }
        at += line.len();
    }
    Err(format!("{name} absent du fichier de clés"))
}

fn quoted(rest: &str) -> Result<&str, String> {
    let a = rest.find('"').ok_or("guillemet manquant")? + 1;
    let b = a + rest[a..].find('"').ok_or("guillemet manquant")?;
    Ok(&rest[a..b])
}

fn hex_bytes(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("hexadécimal de longueur impaire".into());
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string())).collect()
}

fn words(rest: &str) -> Result<[u32; 8], String> {
    let a = rest.find('(').ok_or("( manquante")? + 1;
    let b = a + rest[a..].find(')').ok_or(") manquante")?;
    let v: Vec<u32> = rest[a..b]
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|t| t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")))
        .map(|h| u32::from_str_radix(h, 16).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    v.try_into().map_err(|_| "8 mots attendus".to_string())
}

pub fn load_keys(path: &str) -> Result<Keys, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let key: [u8; 32] = hex_bytes(quoted(assignment(&text, "SAVE_KEY")?)?)?
        .try_into()
        .map_err(|_| "SAVE_KEY: 32 octets attendus")?;
    let ctr: [u8; 16] = hex_bytes(quoted(assignment(&text, "INITIAL_COUNTER")?)?)?
        .try_into()
        .map_err(|_| "INITIAL_COUNTER: 16 octets attendus")?;
    let inner = words(assignment(&text, "INNER_STATE")?)?;
    let outer = words(assignment(&text, "OUTER_STATE")?)?;
    let mut h = Sha256::new();
    h.update(b"save-garage xbox keys v1\0");
    h.update(key);
    h.update(ctr);
    for w in inner.iter().chain(&outer) {
        h.update(w.to_be_bytes());
    }
    let fp: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if fp != FINGERPRINT {
        return Err("ce fichier ne contient pas les clés du jeu (empreinte différente)".into());
    }
    Ok(Keys { key, ctr, inner, outer })
}

// ---------------------------------------------------------------- checksums, cipher, trailer

/// Jenkins one-at-a-time over signed bytes, as the game hashes.
pub fn joaat(data: &[u8], seed: u32) -> u32 {
    let mut x = seed;
    for &c in data {
        x = x.wrapping_add(c as i8 as i32 as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

fn name_hash(s: &str) -> u32 {
    joaat(s.to_ascii_lowercase().as_bytes(), 0)
}

fn checksum(head: &[u8]) -> u32 {
    let mut h = head[..HDR].to_vec();
    h[0x160..0x164].fill(0);
    joaat(&h, SEED)
}

fn ctr_apply(k: &Keys, data: &mut [u8]) {
    // AES-256-CTR, 128-bit big-endian counter from the game's fixed start
    let mut c = ctr::Ctr128BE::<Aes256>::new_from_slices(&k.key, &k.ctr).expect("tailles de clé");
    c.apply_keystream(data);
}

/// SHA-256 of a message whose first 64-byte block (an HMAC pad, not given) left the hash in `state`.
fn sha256_resume(state: &[u32; 8], msg: &[u8]) -> [u8; 32] {
    let total = 64 + msg.len() as u64;
    let mut d = msg.to_vec();
    d.push(0x80);
    while d.len() % 64 != 56 {
        d.push(0);
    }
    d.extend_from_slice(&(total * 8).to_be_bytes());
    let blocks: Vec<GenericArray<u8, sha2::digest::consts::U64>> =
        d.chunks_exact(64).map(|c| *GenericArray::from_slice(c)).collect();
    let mut s = *state;
    sha2::compress256(&mut s, &blocks);
    let mut out = [0u8; 32];
    for (i, w) in s.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
    }
    out
}

fn tag(k: &Keys, covered: &[u8]) -> [u8; 32] {
    sha256_resume(&k.outer, &sha256_resume(&k.inner, covered))
}

// ---------------------------------------------------------------- container <-> JSAV

pub fn unpack(k: &Keys, raw: &[u8]) -> Result<Vec<u8>, String> {
    if raw.len() < HDR + TAG || &raw[..4] != b"ASAV" || u32_at(raw, 0x10) != 0x180 {
        return Err("pas une sauvegarde d'histoire chiffrée (ASAV)".into());
    }
    let (clear, decoded, end) = (u32_at(raw, 0x18) as usize, u32_at(raw, 0x1C) as usize, u32_at(raw, 0x168) as usize);
    if end != raw.len() || checksum(raw) != u32_at(raw, 0x160) || decoded < HDR {
        return Err("en-tête ASAV invalide (taille ou checksum)".into());
    }
    if tag(k, &raw[..end - TAG])[..] != raw[end - TAG..end] {
        return Err("signature d'intégrité invalide".into());
    }
    let mut comp = raw[HDR..end - TAG].to_vec();
    ctr_apply(k, &mut comp);
    let pad = *comp.last().ok_or("données vides")? as usize;
    if !(1..=16).contains(&pad) || comp.len() < pad || comp[comp.len() - pad..].iter().any(|&b| b as usize != pad) {
        return Err("padding invalide".into());
    }
    comp.truncate(comp.len() - pad);
    if HDR + comp.len() != clear {
        return Err("taille compressée incohérente".into());
    }
    let jsav = lz4_flex::block::decompress(&comp, decoded - HDR).map_err(|e| format!("LZ4: {e}"))?;
    if jsav.len() != decoded - HDR || !jsav.starts_with(b"JSAV") {
        return Err("contenu JSAV invalide".into());
    }
    Ok(jsav)
}

/// A new container holding `jsav`, with the template's header (title, slot, time...). Re-read before returning.
pub fn pack(k: &Keys, jsav: &[u8], template: &[u8]) -> Result<Vec<u8>, String> {
    let comp = lz4_flex::block::compress(jsav);
    let pad = 16 - comp.len() % 16;
    let mut ct = comp.clone();
    ct.extend(std::iter::repeat(pad as u8).take(pad));
    ctr_apply(k, &mut ct);
    let mut out = template[..HDR].to_vec();
    put_u32(&mut out, 0x18, (HDR + comp.len()) as u32);
    put_u32(&mut out, 0x1C, (HDR + jsav.len()) as u32);
    put_u32(&mut out, 0x168, (HDR + ct.len() + TAG) as u32);
    let c = checksum(&out);
    put_u32(&mut out, 0x160, c);
    out.extend_from_slice(&ct);
    let t = tag(k, &out);
    out.extend_from_slice(&t);
    if unpack(k, &out)? != jsav {
        return Err("la sauvegarde recréée ne se relit pas à l'identique".into());
    }
    Ok(out)
}

/// The 296-byte "Save Game Header" blob (`1`) the Xbox build keeps next to the data blob (`0`).
pub fn save_game_header(data: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; 0x128];
    put_u32(&mut b, 0, 6);
    put_u32(&mut b, 4, data.len() as u32);
    put_u32(&mut b, 8, joaat(data, 0));
    b[0x10..0x18].copy_from_slice(&data[0x20..0x28]);
    b[0x18..0x1C].copy_from_slice(&data[0x154..0x158]);
    b[0x1C..0x24].copy_from_slice(&data[0x18..0x20]);
    b[0x24..0x124].copy_from_slice(&data[0x28..0x128]);
    let mut x = 0;
    for (lo, hi) in [(0x10, 0x18), (0x24, 0x124), (0x18, 0x1C), (0x1C, 0x20), (0x20, 0x24), (0x08, 0x0C)] {
        x = joaat(&b[lo..hi], x);
    }
    put_u32(&mut b, 0x0C, x);
    b
}

// ---------------------------------------------------------------- JSAV blocks

fn index(j: &[u8]) -> Result<Vec<[u32; 5]>, String> {
    if j.len() < 16 || &j[..4] != b"JSAV" || u32_at(j, 4) != 3 {
        return Err("JSAV v3 attendu".into());
    }
    let n = (u32_at(j, 8) + u32_at(j, 12)) as usize;
    if n == 0 || 16 + 20 * n > j.len() {
        return Err("index JSAV invalide".into());
    }
    let v: Vec<[u32; 5]> = (0..n).map(|k| std::array::from_fn(|i| u32_at(j, 16 + 20 * k + 4 * i))).collect();
    if v.iter().any(|e| e[3] as usize + e[4] as usize > j.len()) {
        return Err("bloc hors du fichier".into());
    }
    Ok(v)
}

/// (hash, JSON text) of every block, in index order.
pub fn blocks(j: &[u8]) -> Result<Vec<(u32, String)>, String> {
    index(j)?
        .iter()
        .map(|e| {
            let t = &j[e[3] as usize..(e[3] + e[4]) as usize];
            String::from_utf8(t.to_vec()).map(|s| (e[0], s)).map_err(|_| format!("bloc {:08x} pas en UTF-8", e[0]))
        })
        .collect()
}

pub fn body(v: &Value) -> Option<&Value> {
    v.as_object()?.values().next()?.as_object()?.values().next()
}

pub fn body_mut(v: &mut Value) -> Option<&mut Value> {
    v.as_object_mut()?.values_mut().next()?.as_object_mut()?.values_mut().next()
}

/// The `$0x<hash>` key a block is built around: `{"$0x<group>":{"$0x<hash>":{...}}}`.
pub fn inner_key(v: &Value) -> Option<String> {
    v.as_object()?.values().next()?.as_object()?.keys().next().cloned()
}

/// The JSAV with some blocks' text replaced: later offsets shift, tail padded to 16 bytes, result re-checked.
pub fn rebuild(j: &[u8], repl: &HashMap<u32, String>) -> Result<Vec<u8>, String> {
    let idx = index(j)?;
    let mut order: Vec<usize> = (0..idx.len()).collect();
    order.sort_by_key(|&k| idx[k][3]);
    let first = idx[order[0]][3] as usize;
    let mut out = j[..first].to_vec();
    let mut last = first;
    let mut pos = vec![(0u32, 0u32); idx.len()];
    for &k in &order {
        let (off, size) = (idx[k][3] as usize, idx[k][4] as usize);
        out.extend_from_slice(&j[last..off]);
        let text = repl.get(&idx[k][0]).map_or(&j[off..off + size], |t| t.as_bytes());
        pos[k] = (out.len() as u32, text.len() as u32);
        out.extend_from_slice(text);
        last = off + size;
    }
    let tail = &j[last..];
    out.extend_from_slice(&tail[..tail.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1)]);
    while out.len() % 16 != 0 {
        out.push(0);
    }
    for (k, (o, s)) in pos.iter().enumerate() {
        put_u32(&mut out, 16 + 20 * k + 12, *o);
        put_u32(&mut out, 16 + 20 * k + 16, *s);
    }
    for (h, t) in blocks(&out)? {
        let v: Value = serde_json::from_str(&t).map_err(|e| format!("bloc {h:08x}: {e}"))?;
        if inner_key(&v) != Some(format!("$0x{h:08x}")) {
            return Err(format!("bloc {h:08x}: structure cassée"));
        }
    }
    let pat = b"{\"CodeSaveBlocks\":[";
    let at = out.windows(pat.len()).position(|w| w == pat).ok_or("corps JSON introuvable")?;
    let end = out.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1);
    serde_json::from_slice::<Value>(&out[at..end]).map_err(|e| format!("corps JSON cassé: {e}"))?;
    Ok(out)
}

/// Indented JSON for editing; arrays of plain values stay on one line.
pub fn pretty(v: &Value) -> String {
    fn go(v: &Value, ind: usize, s: &mut String) {
        let pad = |n: usize| "  ".repeat(n);
        match v {
            Value::Object(m) if !m.is_empty() => {
                s.push_str("{\n");
                for (i, (k, x)) in m.iter().enumerate() {
                    s.push_str(&pad(ind + 1));
                    s.push_str(&serde_json::to_string(k).unwrap());
                    s.push_str(": ");
                    go(x, ind + 1, s);
                    s.push_str(if i + 1 < m.len() { ",\n" } else { "\n" });
                }
                s.push_str(&pad(ind));
                s.push('}');
            }
            Value::Array(a) if a.iter().any(|x| x.is_object() || x.is_array()) => {
                s.push_str("[\n");
                for (i, x) in a.iter().enumerate() {
                    s.push_str(&pad(ind + 1));
                    go(x, ind + 1, s);
                    s.push_str(if i + 1 < a.len() { ",\n" } else { "\n" });
                }
                s.push_str(&pad(ind));
                s.push(']');
            }
            _ => s.push_str(&v.to_string()),
        }
    }
    let mut s = String::new();
    go(v, 0, &mut s);
    s
}

pub fn block_name(h: u32) -> Option<&'static str> {
    NAMES.iter().find(|n| n.0 == h).map(|n| n.1)
}

// From Save Garage engine/savekeys.py SECTION_NAMES, plus the two blocks the money edit uses.
const NAMES: &[(u32, &str)] = &[
    (0x00894282, "StuntJumps"), (0x029bbf82, "MasterVersion"), (0x0635cbd9, "Stats"), (0x138c815f, "ScriptLaw"),
    (0x1ed95b5e, "ScriptRadioFlow"), (0x1f85d07f, "ScriptItemEffect"), (0x20c37cf5, "ScriptAppearanceDirector"),
    (0x227edfca, "AIDialogue"), (0x22a87829, "PlayerCharacter"), (0x3000010d, "Challenges"),
    (0x39f9d084, "ScriptVehicleTracking"), (0x3a4cbf5d, "Robbery"), (0x46f14889, "ScriptCharacterPhysique"),
    (0x4bd07eca, "ScriptVehicleSummoner"), (0x4d0260c2, "ScriptPartnerSwitcher"), (0x5299e475, "ScriptGameCompletion"),
    (0x5399d3f4, "Persistence"), (0x557e6aef, "ScriptSocialMedia"), (0x56115c7a, "ScriptChitChat"),
    (0x56e4cf96, "PersChars"), (0x6296c122, "ScriptBankLedger"), (0x63872e4a, "ScriptPersistentProps"),
    (0x658093ff, "ScriptPodcastEpisode"), (0x6ac593ca, "FogOfWar"), (0x72194fcc, "Garages"), (0x7459c1a4, "ScriptShops"),
    (0x765fb4e3, "SimpleVariables"), (0x7dae2735, "MiniMap"), (0x7e56d644, "Vehicles"),
    (0x822c98af, "ScriptPartnerFencing"), (0x82d20a80, "ScriptCachedTimer"), (0x8496351d, "ContentTags"),
    (0x86572177, "ScriptAmbientObjective"), (0x8aea0b6b, "ScriptSportsActivities"), (0x8f773abc, "ScriptArcadeGames"),
    (0x930cf081, "ScriptTemperament"), (0x94038a79, "ScriptNewsApp"), (0x940e954d, "Discovery"),
    (0x9653b39d, "PlayerAppearance"), (0x96f1a1c3, "ScriptCellphoneSim"), (0x996ec08e, "Photos"),
    (0x9eb34864, "RadioStations"), (0xa59a2a6d, "ScriptAmbientInteraction"), (0xb2a81841, "Camera"), (0xb86613ff, "Audio"),
    (0xb9d00096, "ScriptCellphoneGallery"), (0xba7a26ca, "ContentPools"), (0xc3fe6d91, "PersistentDataStore"),
    (0xc5c89169, "ScriptContentPersistent"), (0xd3f59a5e, "Inventory"), (0xd78473bf, "ScriptTextMessage"),
    (0xd7bab5ff, "ScriptEntityInteraction"), (0xd9851844, "ScriptFlow"), (0xdd2f5bec, "ScriptFence"),
    (0xded7dcd6, "ScriptTimeOfDayCheckpoint"), (0xdee848ca, "Enterprises"), (0xe20d2759, "ScriptOutfits"),
    (0xe239d1ec, "ScriptUGCPhotos"), (0xe528fe31, "PlayerPed"), (0xe83610aa, "ScriptMissionChallenges"),
    (0xe9bcf3c7, "ScriptHeist"), (0xec2a7ce9, "ScriptInitialSpawn"), (0xf0e30b1d, "ScriptTutorials"),
    (0xf3b0a9d2, "InGameMedia"), (0xf74954e3, "ScriptPlayerCharacterSchedule"), (0xf7b54200, "ScriptMediaDisplay"),
    (0xfdc1a7e8, "Factions"),
];

// ---------------------------------------------------------------- money

const MONEY: i64 = 0x7c40_7083;
const CASH: i64 = 0xf824_8dc6;
const FROZEN: i64 = 0xb26a_d4a1;
const STASH_BOX: i64 = 0xf03a_f3b9;
const RAINY_BOX: i64 = 0x809f_0363;
const BANK_CAPS: [(i64, i64); 4] = [(0x006854cf, 15_000), (0x81cc2559, 85_000), (0x9e5f7b71, 400_000), (0x33aff5cf, 1_500_000)];
// ponytail: the savings tiers schema.go knows; a save holding another tier shows no row for it
const SAV_CAPS: [(i64, i64); 2] = [(0x937a1270, 5_000), (0x788d0627, 95_000)];
pub const KINDS: [&str; 6] = ["lucia", "jason", "stash", "bank", "savings", "rainy"];

pub struct MoneyRow {
    pub ci: usize,
    pub row: usize,
    pub kind: &'static str,
    pub amount: i64,
    pub cap: i64,
    pub frozen: bool,
}

fn arr(v: &Value) -> Vec<i64> {
    let a = v.get("$data").unwrap_or(v);
    a.as_array()
        .map(|a| a.iter().map(|x| x.as_i64().or_else(|| x.as_u64().map(|u| u as i64)).unwrap_or(0)).collect())
        .unwrap_or_default()
}

/// Same array, `$data` inside or not.
fn data_mut(cell: &mut Value) -> &mut Value {
    let has = cell.get("$data").is_some();
    if has {
        &mut cell["$data"]
    } else {
        cell
    }
}

fn cap_of(table: &[(i64, i64)], slot: i64) -> Option<i64> {
    table.iter().find(|t| t.0 == slot).map(|t| t.1)
}

/// Money rows of Lucia's (0) and Jason's (1) inventories; `inv` is the Inventory block's body.
pub fn money_rows(inv: &Value) -> Result<Vec<MoneyRow>, String> {
    let conts = inv.get("$0x789bdd41").and_then(Value::as_array).ok_or("inventaire: liste des conteneurs absente")?;
    let mut out = vec![];
    for (ci, c) in conts.iter().enumerate().take(2) {
        let s = &c["$0xfc8f2620"];
        let [uids, items, slots, amts, parents] =
            ["$0xb4bfeab1", "$0xbe8e255c", "$0x12ae4287", "$0xe3fead7a", "$0xc5730137"].map(|k| arr(&s[k]));
        let reg = arr(&c["$0xd558e4da"]);
        let item_of: HashMap<i64, i64> = uids.iter().copied().zip(items.iter().copied()).collect();
        let parent_of: HashMap<i64, i64> = uids.iter().copied().zip(parents.iter().copied()).collect();
        for r in 0..items.len().min(slots.len()).min(amts.len()) {
            if items[r] != MONEY {
                continue;
            }
            let (mut chain, mut p) = (vec![], parents.get(r).copied().unwrap_or(-1));
            for _ in 0..6 {
                if p < 0 || p as usize >= reg.len() {
                    break;
                }
                let uid = reg[p as usize];
                chain.push(item_of.get(&uid).copied().unwrap_or(0));
                p = parent_of.get(&uid).copied().unwrap_or(-1);
            }
            let (kind, cap) = if slots[r] == CASH {
                if chain.contains(&STASH_BOX) {
                    ("stash", 20_000)
                } else if chain.contains(&RAINY_BOX) {
                    ("rainy", 1_000_000)
                } else if ci == 0 {
                    ("lucia", 20_000)
                } else {
                    ("jason", 20_000)
                }
            } else if let (0, Some(cap)) = (ci, cap_of(&BANK_CAPS, slots[r])) {
                ("bank", cap)
            } else if let (0, Some(cap)) = (ci, cap_of(&SAV_CAPS, slots[r])) {
                ("savings", cap)
            } else {
                continue;
            };
            out.push(MoneyRow { ci, row: r, kind, amount: amts[r], cap, frozen: chain.contains(&FROZEN) });
        }
    }
    Ok(out)
}

/// Sets each row to `new` (same order as `rows`) in the Inventory body and keeps the Stats mirrors in sync:
/// pocket 265 per owner (1 Lucia, 2 Jason), stash 266, bank 262, savings 275, total 274 = pocket + bank + stash.
pub fn apply_money(inv: &mut Value, stats: &mut Value, rows: &[MoneyRow], new: &[i64]) -> Result<Vec<String>, String> {
    let mut deltas = vec![];
    for kind in KINDS {
        let (mut old, mut nv, mut any) = (0, 0, false);
        for (r, &n) in rows.iter().zip(new) {
            if r.kind != kind {
                continue;
            }
            if !(0..=r.cap).contains(&n) {
                return Err(format!("{kind}: {n} $ hors de 0..{} $", r.cap));
            }
            if r.frozen && n != r.amount {
                return Err(format!("{kind}: compte gelé (début d'histoire), modification refusée"));
            }
            (old, nv, any) = (old + r.amount, nv + n, true);
        }
        if any && old != nv {
            deltas.push((kind, old, nv));
        }
    }
    let conts = inv.get_mut("$0x789bdd41").and_then(Value::as_array_mut).ok_or("inventaire: liste absente")?;
    for (r, &n) in rows.iter().zip(new) {
        if n != r.amount {
            data_mut(&mut conts[r.ci]["$0xfc8f2620"]["$0xe3fead7a"])[r.row] = Value::from(n);
        }
    }
    let names = arr(&stats["$0x50983a95"]);
    let base = |name: &str, fallback: i64| {
        let h = name_hash(name) as i64;
        names.iter().position(|&x| x == h).map_or(fallback, |p| p as i64)
    };
    let (bank, pocket, stash, total, sav) = (
        base("moneyownednowbank", 262),
        base("moneyownednowpocket", 265),
        base("moneyownednowstash", 266),
        base("moneyownednow", 274),
        base("moneyownednowsavings", 275),
    );
    let ig = &mut stats["$0x97232209"];
    let (ids, owners, old_vals) = (arr(&ig["$0x92f37a48"]), arr(&ig["$0x46be9d78"]), arr(&ig["$0x450ce2f0"]));
    let n = old_vals.len().min(ids.len()).min(owners.len());
    let mut vals = old_vals.clone();
    for &(kind, old, nv) in &deltas {
        let (stat, owner) = match kind {
            "lucia" => (pocket, Some(1)),
            "jason" => (pocket, Some(2)),
            "stash" => (stash, None),
            "bank" => (bank, None),
            "savings" => (sav, None),
            _ => continue, // rainy day fund: no mirror known
        };
        for i in 0..n {
            let hit = ids[i] == stat && owner.map_or(old_vals[i] == old, |o| owners[i] == o);
            if !hit {
                continue;
            }
            vals[i] = nv;
            if kind != "savings" {
                for j in 0..n {
                    if ids[j] == total && owners[j] == owners[i] {
                        vals[j] = (vals[j] + nv - old).max(0);
                    }
                }
            }
        }
    }
    let target = data_mut(&mut ig["$0x450ce2f0"]);
    for (i, (&o, &v)) in old_vals.iter().zip(&vals).enumerate() {
        if o != v {
            target[i] = Value::from(v);
        }
    }
    Ok(deltas.iter().map(|(k, o, v)| format!("{k}: {o} $ -> {v} $")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the backup made before the first edit; skipped when it isn't there.
    #[test]
    fn real_save_round_trips() {
        let dir = r"E:\Gimzzy-Larp\data\7952987A-backup-2026-12-07\saves\0009000000000001\00000000-0000-0000-0000-00007952987a\SARC0015~f3ad35e1a05a7da0\v245";
        let (Ok(raw), Ok(hdr)) = (std::fs::read(format!("{dir}/0")), std::fs::read(format!("{dir}/1"))) else {
            eprintln!("sauvegarde de test absente, ignoré");
            return;
        };
        let k = load_keys(concat!(env!("CARGO_MANIFEST_DIR"), "/gta6_save_tool.py.txt")).unwrap();
        let j = unpack(&k, &raw).unwrap();
        assert_eq!(save_game_header(&raw), hdr);
        assert_eq!(rebuild(&j, &HashMap::new()).unwrap(), j);
        assert_eq!(unpack(&k, &pack(&k, &j, &raw).unwrap()).unwrap(), j);
        let bl = blocks(&j).unwrap();
        let text = |h: u32| bl.iter().find(|b| b.0 == h).unwrap().1.as_str();
        for h in [INV, STATS] {
            let v: Value = serde_json::from_str(text(h)).unwrap();
            assert_eq!(serde_json::to_string(&v).unwrap(), text(h), "bloc {h:08x} pas réécrit à l'identique");
        }
        let mut inv: Value = serde_json::from_str(text(INV)).unwrap();
        let mut st: Value = serde_json::from_str(text(STATS)).unwrap();
        let rows = money_rows(body(&inv).unwrap()).unwrap();
        assert!(!rows.is_empty());
        let caps: Vec<i64> = rows.iter().map(|r| r.cap).collect();
        apply_money(body_mut(&mut inv).unwrap(), body_mut(&mut st).unwrap(), &rows, &caps).unwrap();
        assert!(money_rows(body(&inv).unwrap()).unwrap().iter().all(|r| r.amount == r.cap));
    }
}
