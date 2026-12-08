//! 自动化:聊天记录、关键字触发指令、定时指令、进服指令、死后重生指令、刷怪连续没打到怪执行回点。
//! 指令以 / 开头就当指令发,否则当聊天消息发。

use std::{
    cell::RefCell,
    collections::HashMap,
    mem,
    time::{Duration, Instant},
};

use azalea::prelude::bevy_ecs;
use azalea::{
    FormattedText, InGameState,
    chat::{ChatReceivedEvent, SendChatEvent},
    ecs::prelude::*,
    entity::LocalEntity,
    packet::game::DeathEvent,
};

use crate::{
    config::Mode,
    runtime::{BotSettings, CombatState, InvWatch, Session, TickCount},
    state::{ChatSpan, Shared},
};
use azalea_chat::style::Style;

#[derive(Component, Default)]
pub struct AutoState {
    /// 这次进服的时间(进服指令延后 3 秒发)
    pub joined_at: Option<Instant>,
    pub join_done: bool,
    pub keyword_last: HashMap<usize, Instant>,
    pub timed_last: HashMap<usize, Instant>,
    pub respawn_at: Option<Instant>,
}

/// 原版 16 色(§0 ~ §f)
const LEGACY_COLORS: [&str; 16] = [
    "#000000", "#0000aa", "#00aa00", "#00aaaa", "#aa0000", "#aa00aa", "#ffaa00", "#aaaaaa", "#555555", "#5555ff", "#55ff55", "#55ffff",
    "#ff5555", "#ff55ff", "#ffff55", "#ffffff",
];

/// 聊天拆成样式相同的段,给界面上色。组件自带的颜色、粗体等照用;
/// 有的服务器把 § 色码直接写在文字里,游戏里也会上色,这里一起解析
fn chat_spans(message: &FormattedText) -> Vec<ChatSpan> {
    let spans = RefCell::new(Vec::<ChatSpan>::new());
    let style = RefCell::new(Style::default());
    message.to_custom_format(
        |_, new| {
            *style.borrow_mut() = new.clone();
            (String::new(), String::new())
        },
        |text| {
            push_legacy(&mut spans.borrow_mut(), text, &style.borrow());
            String::new()
        },
        |_| String::new(),
        &Style::default(),
    );
    spans.into_inner()
}

fn push_legacy(out: &mut Vec<ChatSpan>, text: &str, style: &Style) {
    let base = ChatSpan {
        t: String::new(),
        c: style.color.as_ref().map(|c| format!("#{:06x}", c.value & 0xffffff)),
        b: style.bold.unwrap_or(false),
        i: style.italic.unwrap_or(false),
        u: style.underlined.unwrap_or(false),
        s: style.strikethrough.unwrap_or(false),
    };
    let mut cur = base.clone();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '§' {
            cur.t.push(ch);
            continue;
        }
        let Some(code) = chars.next() else { break };
        flush_span(out, &mut cur);
        match code.to_ascii_lowercase() {
            // 换颜色会把粗体之类的一起清掉,和游戏里一样
            c @ ('0'..='9' | 'a'..='f') => {
                cur = ChatSpan { c: Some(LEGACY_COLORS[c.to_digit(16).unwrap_or(15) as usize].to_owned()), ..Default::default() }
            }
            'l' => cur.b = true,
            'o' => cur.i = true,
            'n' => cur.u = true,
            'm' => cur.s = true,
            'r' => cur = base.clone(),
            _ => {}
        }
    }
    flush_span(out, &mut cur);
}

/// 攒好的字放进结果:样式和上一段一样就接上
fn flush_span(out: &mut Vec<ChatSpan>, cur: &mut ChatSpan) {
    if cur.t.is_empty() {
        return;
    }
    let text = mem::take(&mut cur.t);
    if let Some(last) = out.last_mut().filter(|l| l.same_style(cur)) {
        last.t.push_str(&text);
        return;
    }
    out.push(ChatSpan { t: text, ..cur.clone() });
}

/// 聊天进日志,顺便看关键字
pub fn on_chat(
    mut events: MessageReader<ChatReceivedEvent>,
    mut bots: Query<(&BotSettings, &mut AutoState), With<LocalEntity>>,
    mut chat: MessageWriter<SendChatEvent>,
    shared: Res<Shared>,
) {
    for event in events.read() {
        let Ok((settings, mut auto)) = bots.get_mut(event.entity) else { continue };
        let message = event.packet.message();
        let text = message.to_string();
        if text.trim().is_empty() {
            continue;
        }
        shared.log_chat(&settings.name, text.clone(), chat_spans(&message));
        let cfg = settings.cfg();
        for (i, rule) in cfg.automation.keyword_rules.iter().enumerate() {
            let keyword = rule.keyword.trim();
            if keyword.is_empty() || !text.contains(keyword) {
                continue;
            }
            let cooldown = Duration::from_secs(rule.cooldown_secs.max(3) as u64);
            if auto.keyword_last.get(&i).is_some_and(|t| t.elapsed() < cooldown) {
                continue;
            }
            auto.keyword_last.insert(i, Instant::now());
            for cmd in rule.commands.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
                chat.write(SendChatEvent { entity: event.entity, content: cmd.to_owned() });
            }
            shared.log(&settings.name, "info", format!("聊天里出现「{keyword}」,已执行设置的指令"));
        }
    }
}

pub fn on_death(mut events: MessageReader<DeathEvent>, mut bots: Query<(&BotSettings, &mut AutoState), With<LocalEntity>>, shared: Res<Shared>) {
    for event in events.read() {
        let Ok((settings, mut auto)) = bots.get_mut(event.entity) else { continue };
        let reason = event.packet.as_ref().map(|p| p.message.to_string()).unwrap_or_default();
        shared.log(&settings.name, "warn", format!("死了 {reason}"));
        auto.respawn_at = Some(Instant::now() + Duration::from_secs(3));
    }
}

/// 刚进游戏(每次重连都算一次)
pub fn on_join(
    mut bots: Query<(&BotSettings, &mut AutoState, &mut CombatState, &mut Session, &mut InvWatch), (With<LocalEntity>, Added<InGameState>)>,
    shared: Res<Shared>,
) {
    for (settings, mut auto, mut combat, mut session, mut watch) in &mut bots {
        auto.joined_at = Some(Instant::now());
        auto.join_done = false;
        combat.last_hit_at = Some(Instant::now());
        // 追怪的中心点按这次上线站的位置重新定
        combat.anchor = None;
        combat.chasing = false;
        combat.chase_goal = None;
        *session = Session::default();
        // 背包统计重新取基准:进服时服务器把整个背包发过来,那不是"捡到的"
        watch.ready = false;
        shared.log(&settings.name, "info", "已进入游戏");
    }
}

pub fn automation_tick(
    tick: Res<TickCount>,
    mut bots: Query<(Entity, &BotSettings, &mut AutoState, &mut CombatState), (With<LocalEntity>, With<InGameState>)>,
    mut chat: MessageWriter<SendChatEvent>,
    shared: Res<Shared>,
) {
    if !tick.0.is_multiple_of(20) {
        return;
    }
    for (bot, settings, mut auto, mut combat) in &mut bots {
        let cfg = settings.cfg();
        let automation = &cfg.automation;
        let mut send = |content: &str| {
            let content = content.trim();
            if !content.is_empty() {
                chat.write(SendChatEvent { entity: bot, content: content.to_owned() });
            }
        };

        if !auto.join_done && auto.joined_at.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) {
            auto.join_done = true;
            for cmd in &automation.join_commands {
                send(cmd);
            }
        }

        if auto.respawn_at.is_some_and(|t| Instant::now() >= t) {
            auto.respawn_at = None;
            for cmd in &cfg.survival.respawn_commands {
                send(cmd);
            }
        }

        for (i, rule) in automation.timed_rules.iter().enumerate() {
            if rule.every_minutes == 0 || rule.commands.is_empty() {
                continue;
            }
            let every = Duration::from_secs(rule.every_minutes as u64 * 60);
            let last = *auto.timed_last.entry(i).or_insert_with(Instant::now);
            if last.elapsed() < every {
                continue;
            }
            auto.timed_last.insert(i, Instant::now());
            for cmd in &rule.commands {
                send(cmd);
            }
        }

        if cfg.mode == Mode::Farm
            && automation.idle_secs > 0
            && !combat.idle_fired
            && combat.last_hit_at.is_some_and(|t| t.elapsed() > Duration::from_secs(automation.idle_secs as u64))
        {
            combat.idle_fired = true;
            send(&automation.idle_command);
            shared.log(&settings.name, "info", format!("连续 {} 秒没打到怪,已执行回点指令", automation.idle_secs));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[test]
    fn spans_keep_component_and_legacy_colors() {
        let json = serde_json::json!({
            "text": "",
            "extra": [
                {"text": "红色", "color": "red"},
                {"text": "粗体金色", "color": "gold", "bold": true},
                {"text": "§a绿色§l加粗§r还原"}
            ]
        });
        let msg = FormattedText::deserialize(&json).unwrap();
        let spans = chat_spans(&msg);
        let view: Vec<(&str, Option<&str>, bool)> = spans.iter().map(|s| (s.t.as_str(), s.c.as_deref(), s.b)).collect();
        assert_eq!(
            view,
            vec![
                ("红色", Some("#ff5555"), false),
                ("粗体金色", Some("#ffaa00"), true),
                ("绿色", Some("#55ff55"), false),
                ("加粗", Some("#55ff55"), true),
                ("还原", None, false),
            ]
        );
    }
}
